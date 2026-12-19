static void checkVT(OSStatus s, const char *msg) {
  if (s)
    throw runtime_error(string(msg) + " (" + to_string(s) + ")");
}
struct Encoder {
  VTCompressionSessionRef session = nullptr;
  vector<uint8_t> bytes;
  int64_t index = 0;
  unsigned hz = 60;
  OSStatus result = 0;
  ~Encoder() {
    if (session) {
      VTCompressionSessionInvalidate(session);
      CFRelease(session);
    }
  }
  void nal(const uint8_t *p, size_t n) {
    bytes.insert(bytes.end(), {0, 0, 0, 1});
    bytes.insert(bytes.end(), p, p + n);
  }
  static void output(void *ref, void *, OSStatus status, VTEncodeInfoFlags, CMSampleBufferRef s) {
    auto e = (Encoder *)ref;
    e->result = status;
    if (status || !s)
      return;
    auto attachments = CMSampleBufferGetSampleAttachmentsArray(s, false);
    if (!attachments || !CFDictionaryContainsKey((CFDictionaryRef)CFArrayGetValueAtIndex(attachments, 0),
                                                 kCMSampleAttachmentKey_NotSync)) {
      auto fmt = CMSampleBufferGetFormatDescription(s);
      for (int i = 0; i < 2; i++) {
        const uint8_t *p;
        size_t n;
        if (!CMVideoFormatDescriptionGetH264ParameterSetAtIndex(fmt, i, &p, &n, nullptr, nullptr))
          e->nal(p, n);
      }
    }
    auto block = CMSampleBufferGetDataBuffer(s);
    size_t n = CMBlockBufferGetDataLength(block);
    vector<uint8_t> avcc(n);
    if (CMBlockBufferCopyDataBytes(block, 0, n, avcc.data()))
      return;
    for (size_t i = 0; i + 4 <= n;) {
      uint32_t len;
      memcpy(&len, &avcc[i], 4);
      i += 4;
      len = CFSwapInt32BigToHost(len);
      if (!len || len > n - i)
        break;
      e->nal(avcc.data() + i, len);
      i += len;
    }
  }
  void open(Capture *c) {
    hz = c->hz;
    NSDictionary *spec =
        @{(__bridge NSString *)kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder : @YES};
    checkVT(VTCompressionSessionCreate(nullptr, c->width, c->height, kCMVideoCodecType_H264,
                                      (__bridge CFDictionaryRef)spec, nullptr, nullptr, output, this,
                                      &session),
           "VideoToolbox encoder");
    int rate = MIN(65000000, MAX(6000000, int(c->width * c->height / 6 * hz)));
    NSDictionary *properties = @{
      (__bridge NSString *)
      kVTCompressionPropertyKey_ProfileLevel : (__bridge NSString *)kVTProfileLevel_H264_High_AutoLevel,
      (__bridge NSString *)kVTCompressionPropertyKey_RealTime : @YES,
      (__bridge NSString *)kVTCompressionPropertyKey_AllowFrameReordering : @NO,
      (__bridge NSString *)kVTCompressionPropertyKey_ExpectedFrameRate : @(hz),
      (__bridge NSString *)kVTCompressionPropertyKey_MaxKeyFrameInterval : @(hz),
      (__bridge NSString *)kVTCompressionPropertyKey_AverageBitRate : @(rate),
      (__bridge NSString *)kVTCompressionPropertyKey_DataRateLimits : @[ @(rate / 32), @0.25 ]
    };
    checkVT(VTSessionSetProperties(session, (__bridge CFDictionaryRef)properties), "H.264 settings");
    checkVT(VTCompressionSessionPrepareToEncodeFrames(session), "Start H.264");
  }
};
extern "C" Encoder *pd_encoder(Capture *c) {
  @autoreleasepool {
    try {
      auto e = make_unique<Encoder>();
      e->open(c);
      return e.release();
    } catch (const exception &x) {
      problem = x.what();
      return nullptr;
    }
  }
}
extern "C" void pd_encoder_free(Encoder *e) { delete e; }
extern "C" void pd_bitrate(Encoder *e, unsigned bits) {
  @autoreleasepool {
    VTSessionSetProperty(e->session, kVTCompressionPropertyKey_AverageBitRate, (__bridge CFNumberRef)@(bits));
  }
}
extern "C" int pd_encode(Encoder *e, CVPixelBufferRef t, bool key, const uint8_t **data) {
  @autoreleasepool {
    try {
      e->bytes.clear();
      NSDictionary *attrs = key ? @{(__bridge NSString *)kVTEncodeFrameOptionKey_ForceKeyFrame : @YES} : nil;
      checkVT(VTCompressionSessionEncodeFrame(e->session, t, CMTimeMake(e->index++, e->hz),
                                             CMTimeMake(1, e->hz), (__bridge CFDictionaryRef)attrs, nullptr,
                                             nullptr),
             "Encode frame");
      checkVT(VTCompressionSessionCompleteFrames(e->session, kCMTimeInvalid), "Finish frame");
      checkVT(e->result, "Encode frame");
      *data = e->bytes.data();
      return int(e->bytes.size());
    } catch (const exception &x) {
      problem = x.what();
      return -1;
    }
  }
}
struct Decoder {
  VTDecompressionSessionRef session = nullptr;
  CMVideoFormatDescriptionRef fmt = nullptr;
  CVPixelBufferRef image = nullptr;
  vector<uint8_t> sps, pps;
  OSStatus status = 0;
  void close() {
    if (session) {
      VTDecompressionSessionInvalidate(session);
      CFRelease(session);
      session = nullptr;
    }
    if (fmt) {
      CFRelease(fmt);
      fmt = nullptr;
    }
  }
  ~Decoder() {
    close();
    if (image)
      CVPixelBufferRelease(image);
  }
  static void out(void *ref, void *, OSStatus s, VTDecodeInfoFlags, CVImageBufferRef im, CMTime, CMTime) {
    auto d = (Decoder *)ref;
    d->status = s;
    if (im)
      d->image = CVPixelBufferRetain(im);
  }
  void open() {
    const uint8_t *sets[] = {sps.data(), pps.data()};
    size_t sizes[] = {sps.size(), pps.size()};
    checkVT(CMVideoFormatDescriptionCreateFromH264ParameterSets(nullptr, 2, sets, sizes, 4, &fmt),
           "H.264 parameters");
    VTDecompressionOutputCallbackRecord cb = {out, this};
    NSDictionary *attrs = @{
      (__bridge id)kCVPixelBufferPixelFormatTypeKey : @(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange),
      (__bridge id)kCVPixelBufferIOSurfacePropertiesKey : @{},
      (__bridge id)kCVPixelBufferMetalCompatibilityKey : @YES
    };
    checkVT(
        VTDecompressionSessionCreate(nullptr, fmt, nullptr, (__bridge CFDictionaryRef)attrs, &cb, &session),
        "VideoToolbox decoder");
    VTSessionSetProperty(session, kVTDecompressionPropertyKey_RealTime, kCFBooleanTrue);
  }
  int decode(const uint8_t *data, size_t n, void **t) {
    if (image) {
      CVPixelBufferRelease(image);
      image = nullptr;
    }
    vector<uint8_t> avcc;
    auto findStart = [&](size_t pos) {
      while (pos + 3 <= n) {
        if (!data[pos] && !data[pos + 1] && data[pos + 2] == 1)
          return pos;
        pos++;
      }
      return n;
    };
    for (size_t i = findStart(0); i < n;) {
      size_t start = i + 3;
      i = findStart(start);
      size_t end = i;
      if (i < n && end > start && !data[end - 1])
        --end;
      if (end <= start)
        continue;
      int type = data[start] & 31;
      if (type == 7 || type == 8) {
        auto &dest = type == 7 ? sps : pps;
        vector<uint8_t> updated(data + start, data + end);
        if (dest != updated) {
          close();
          dest = updated;
        }
        continue;
      }
      uint32_t len = CFSwapInt32HostToBig(uint32_t(end - start));
      auto p = (uint8_t *)&len;
      avcc.insert(avcc.end(), p, p + 4);
      avcc.insert(avcc.end(), data + start, data + end);
    }
    if (avcc.empty() || sps.empty() || pps.empty())
      return 0;
    if (!session)
      open();
    CMBlockBufferRef block = nullptr;
    size_t size = avcc.size();
    checkVT(CMBlockBufferCreateWithMemoryBlock(nullptr, avcc.data(), size, kCFAllocatorNull, nullptr, 0, size,
                                              0, &block),
           "Video block");
    CMSampleBufferRef sample = nullptr;
    auto s = CMSampleBufferCreateReady(nullptr, block, fmt, 1, 0, nullptr, 1, &size, &sample);
    CFRelease(block);
    checkVT(s, "Video sample");
    s = VTDecompressionSessionDecodeFrame(session, sample, 0, nullptr, nullptr);
    VTDecompressionSessionWaitForAsynchronousFrames(session);
    CFRelease(sample);
    if (s || status)
      return 0;
    *t = image;
    return image ? 1 : 0;
  }
};
extern "C" Decoder *pd_decoder(void *, unsigned) { return new Decoder(); }
extern "C" int pd_decode(Decoder *d, const uint8_t *data, int n, void **texture) {
  @autoreleasepool {
    try {
      return d->decode(data, n, texture);
    } catch (const exception &e) {
      problem = e.what();
      return -1;
    }
  }
}
extern "C" void pd_decoder_free(Decoder *d) { delete d; }
