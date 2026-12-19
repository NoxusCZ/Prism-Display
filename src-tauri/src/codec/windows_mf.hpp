#include <mfapi.h>
#include <mfidl.h>
#include <mferror.h>
#include <mftransform.h>
#include <codecapi.h>
#include <wmcodecdsp.h>
#include <chrono>
#include <condition_variable>
#include <mutex>
#include <wrl/implements.h>
struct Media {
  HRESULT init = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
  Media() { check(MFStartup(MF_VERSION), "Start Media Foundation"); }
  ~Media() {
    MFShutdown();
    if (SUCCEEDED(init))
      CoUninitialize();
  }
};
struct Processor {
  ComPtr<ID3D11VideoDevice> vd;
  ComPtr<ID3D11VideoContext> vc;
  ComPtr<ID3D11VideoProcessorEnumerator> types;
  ComPtr<ID3D11VideoProcessor> engine;
  unsigned iw = 0, ih = 0, ow = 0, oh = 0;
  void convert(ID3D11Texture2D *src, UINT slice, ID3D11Texture2D *dst, RECT *rect = nullptr) {
    D3D11_TEXTURE2D_DESC in = {}, out = {};
    src->GetDesc(&in);
    dst->GetDesc(&out);
    if (!engine || iw != in.Width || ih != in.Height || ow != out.Width || oh != out.Height) {
      ComPtr<ID3D11Device> device;
      src->GetDevice(&device);
      ComPtr<ID3D11DeviceContext> context;
      device->GetImmediateContext(&context);
      check(device.As(&vd), "GPU video conversion unavailable");
      check(context.As(&vc), "No video context");
      D3D11_VIDEO_PROCESSOR_CONTENT_DESC d = {};
      d.InputFrameFormat = D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE;
      d.InputWidth = iw = in.Width;
      d.InputHeight = ih = in.Height;
      d.OutputWidth = ow = out.Width;
      d.OutputHeight = oh = out.Height;
      d.InputFrameRate = d.OutputFrameRate = {60, 1};
      d.Usage = D3D11_VIDEO_USAGE_PLAYBACK_NORMAL;
      check(vd->CreateVideoProcessorEnumerator(&d, types.ReleaseAndGetAddressOf()), "No processor formats");
      check(vd->CreateVideoProcessor(types.Get(), 0, engine.ReleaseAndGetAddressOf()), "No video processor");
      vc->VideoProcessorSetStreamAutoProcessingMode(engine.Get(), 0, FALSE);
    }
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC a = {};
    a.ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D;
    a.Texture2D.ArraySlice = slice;
    ComPtr<ID3D11VideoProcessorInputView> input;
    check(vd->CreateVideoProcessorInputView(src, types.Get(), &a, &input), "Unsupported GPU input");
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC b = {};
    b.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D;
    ComPtr<ID3D11VideoProcessorOutputView> output;
    check(vd->CreateVideoProcessorOutputView(dst, types.Get(), &b, &output), "Unsupported GPU output");
    if (rect)
      vc->VideoProcessorSetStreamDestRect(engine.Get(), 0, TRUE, rect);
    D3D11_VIDEO_PROCESSOR_STREAM stream = {};
    stream.Enable = TRUE;
    stream.pInputSurface = input.Get();
    check(vc->VideoProcessorBlt(engine.Get(), output.Get(), 0, 1, &stream), "GPU conversion failed");
  }
};
static ComPtr<IMFMediaType> format(GUID type, UINT w, UINT h, UINT hz) {
  ComPtr<IMFMediaType> m;
  check(MFCreateMediaType(&m), "Media type");
  m->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video);
  m->SetGUID(MF_MT_SUBTYPE, type);
  m->SetUINT32(MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive);
  MFSetAttributeSize(m.Get(), MF_MT_FRAME_SIZE, w, h);
  MFSetAttributeRatio(m.Get(), MF_MT_FRAME_RATE, hz, 1);
  MFSetAttributeRatio(m.Get(), MF_MT_PIXEL_ASPECT_RATIO, 1, 1);
  return m;
}
static ComPtr<IMFSample> sampleWith(IMFMediaBuffer *buffer) {
  ComPtr<IMFSample> s;
  check(MFCreateSample(&s), "Sample");
  check(s->AddBuffer(buffer), "Sample buffer");
  return s;
}
static ComPtr<IMFMediaBuffer> memory(DWORD n) {
  ComPtr<IMFMediaBuffer> b;
  check(MFCreateMemoryBuffer(n, &b), "Media memory");
  return b;
}
struct Transform {
  Media media;
  ComPtr<IMFDXGIDeviceManager> manager;
  ComPtr<IMFTransform> mft;
  ComPtr<ICodecAPI> api;
  LONGLONG pts = 0, duration = 0;
  DWORD input = 0, output = 0;
  void set(const GUID &id, ULONG value, VARTYPE type = VT_UI4) {
    VARIANT v = {};
    v.vt = type;
    if (type == VT_BOOL)
      v.boolVal = value ? VARIANT_TRUE : VARIANT_FALSE;
    else
      v.ulVal = value;
    if (api)
      api->SetValue(&id, &v);
  }
  void setup(ID3D11Device *device, UINT hz) {
    duration = 10000000 / hz;
    mft->GetStreamIDs(1, &input, 1, &output);
    mft.As(&api);
    set(CODECAPI_AVLowLatencyMode, 1, VT_BOOL);
    ComPtr<IMFAttributes> attrs;
    if (SUCCEEDED(mft->GetAttributes(&attrs))) {
      attrs->SetUINT32(MF_LOW_LATENCY, 1);
      attrs->SetUINT32(MF_TRANSFORM_ASYNC_UNLOCK, TRUE);
    }
    if (device) {
      UINT token;
      check(MFCreateDXGIDeviceManager(&token, manager.ReleaseAndGetAddressOf()), "DXGI manager");
      check(manager->ResetDevice(device, token), "DXGI device");
      check(mft->ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, (ULONG_PTR)manager.Get()),
            "Codec cannot accept D3D11");
    }
  }
  void start() {
    check(mft->ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0), "Start codec");
    check(mft->ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0), "Start video");
  }
  void push(IMFMediaBuffer *b) {
    auto s = sampleWith(b);
    submit(s.Get());
  }
  void submit(IMFSample *s) {
    s->SetSampleTime(pts);
    s->SetSampleDuration(duration);
    pts += duration;
    check(mft->ProcessInput(input, s, 0), "Submit frame");
  }
  HRESULT pull(ComPtr<IMFSample> &s) {
    MFT_OUTPUT_STREAM_INFO info = {};
    check(mft->GetOutputStreamInfo(output, &info), "Output formats");
    if (!(info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES))
      s = sampleWith(memory(max(info.cbSize, 1UL)).Get());
    MFT_OUTPUT_DATA_BUFFER o = {};
    o.dwStreamID = output;
    o.pSample = s.Get();
    DWORD status = 0;
    auto hr = mft->ProcessOutput(0, 1, &o, &status);
    if (o.pEvents)
      o.pEvents->Release();
    if (o.pSample != s.Get())
      s.Attach(o.pSample);
    return hr;
  }
  ~Transform() {
    if (mft) {
      mft->ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
      mft->ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
    }
  }
};
// A callback owns no encoder pointer. A late completion after a timeout
// can safely release its result even if the encoder has been replaced.
struct EncoderEvent final : Microsoft::WRL::RuntimeClass<
    Microsoft::WRL::RuntimeClassFlags<Microsoft::WRL::ClassicCom>, IMFAsyncCallback> {
  mutex lock;
  condition_variable ready;
  ComPtr<IMFAsyncResult> completion;
  bool expired = false;
  STDMETHODIMP GetParameters(DWORD *, DWORD *) override { return E_NOTIMPL; }
  STDMETHODIMP Invoke(IMFAsyncResult *result) override {
    lock_guard<mutex> guard(lock);
    if (!expired) {
      completion = result;
      ready.notify_one();
    }
    return S_OK;
  }
  HRESULT wait(IMFMediaEventGenerator *events, IMFMediaEvent **event, ULONGLONG until) {
    auto hr = events->BeginGetEvent(this, nullptr);
    if (FAILED(hr)) return hr;
    unique_lock<mutex> guard(lock);
    auto now = GetTickCount64();
    if (!ready.wait_for(guard, chrono::milliseconds(until > now ? until - now : 0),
                        [this] { return completion.Get() != nullptr; })) {
      expired = true;
      return HRESULT_FROM_WIN32(ERROR_TIMEOUT);
    }
    auto result = std::move(completion);
    guard.unlock();
    return events->EndGetEvent(result.Get(), event);
  }
};
struct Encoder : Transform {
  Capture *cap = nullptr;
  Processor processor;
  ComPtr<IMFMediaEventGenerator> events;
  int credit = 0;
  ComPtr<ID3D11Texture2D> softwareSurface, staging;
  ComPtr<IMFVideoSampleAllocatorEx> pool;
  void preparePool(IMFMediaType *type) {
    // Let Media Foundation return a sample only once the encoder releases it.
    ComPtr<IMFAttributes> attrs;
    ComPtr<IMFVideoSampleAllocatorEx> allocator;
    if (SUCCEEDED(MFCreateAttributes(&attrs, 1)) &&
        SUCCEEDED(attrs->SetUINT32(MF_SA_D3D11_BINDFLAGS, D3D11_BIND_RENDER_TARGET)) &&
        SUCCEEDED(MFCreateVideoSampleAllocatorEx(IID_PPV_ARGS(&allocator))) &&
        SUCCEEDED(allocator->SetDirectXManager(manager.Get())) &&
        SUCCEEDED(allocator->InitializeSampleAllocatorEx(2, 5, attrs.Get(), type)))
      pool = allocator;
  }
  vector<BYTE> bytes, headers;
  void configure(bool hw) {
    auto w = cap->width, h = cap->height, hz = cap->hz;
    setup(hw ? cap->device.Get() : nullptr, hz);
    set(CODECAPI_AVEncMPVDefaultBPictureCount, 0);
    set(CODECAPI_AVEncMPVGOPSize, hz);
    set(CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_CBR);
    auto target = format(MFVideoFormat_H264, w, h, hz);
    target->SetUINT32(MF_MT_AVG_BITRATE, clamp(w * h / 6 * hz, 6000000u, 65000000u));
    target->SetUINT32(MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High);
    check(mft->SetOutputType(output, target.Get(), 0), "Configure H.264 output");
    auto source = format(MFVideoFormat_NV12, w, h, hz);
    check(mft->SetInputType(input, source.Get(), 0), "Configure NV12 input");
    pool.Reset();
    if (hw)
      preparePool(source.Get());
    if (hw)
      check(mft.As(&events), "Missing MFT events");
    start();
  }
  void open(Capture *c) {
    cap = c;
    MFT_REGISTER_TYPE_INFO in = {MFMediaType_Video, MFVideoFormat_NV12},
                           out = {MFMediaType_Video, MFVideoFormat_H264};
    IMFActivate **list = nullptr;
    UINT32 count = 0;
    bool ok = false;
    if (SUCCEEDED(MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
                            &in, &out, &list, &count))) {
      for (UINT i = 0; i < count; i++) {
        if (!ok && SUCCEEDED(list[i]->ActivateObject(IID_PPV_ARGS(&mft)))) {
          try {
            configure(true);
            ok = true;
          } catch (const exception &) {
            events.Reset();
            api.Reset();
            mft.Reset();
            manager.Reset();
            list[i]->ShutdownObject();
            input = output = 0;
          }
        }
        list[i]->Release();
      }
      CoTaskMemFree(list);
    }
    if (!ok)
      software();
  }
  void software() {
    // Some MFTs successfully negotiate NV12 but reject textures from a different adapter.
    if(mft) mft->ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
    events.Reset();
    api.Reset();
    mft.Reset();
    manager.Reset();
    input = output = 0;
    headers.clear();
    check(CoCreateInstance(CLSID_CMSH264EncoderMFT, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&mft)),
          "No H.264 encoder");
    configure(false);
  }
  bool waitEvent(bool needInput) {
    if (!events)
      return true;
    auto until = GetTickCount64() + 350;
    while (GetTickCount64() < until) {
      if (needInput && credit > 0) {
        --credit;
        return true;
      }
      ComPtr<IMFMediaEvent> e;
      auto callback = Microsoft::WRL::Make<EncoderEvent>();
      if (!callback) throw runtime_error("Unable to allocate encoder event.");
      auto hr = callback->wait(events.Get(), &e, until);
      check(hr, "Encoder events");
      MediaEventType type;
      e->GetType(&type);
      e->GetStatus(&hr);
      check(hr, "GPU encoder");
      if (type == METransformNeedInput)
        ++credit;
      if (type == METransformHaveOutput)
        return true;
    }
    throw runtime_error("Hardware encoder did not respond.");
  }
  void encode(ID3D11Texture2D *frame, bool key) {
    bytes.clear();
    auto w = cap->width, h = cap->height;
    D3D11_TEXTURE2D_DESC d = {};
    d.Width = w;
    d.Height = h;
    d.MipLevels = d.ArraySize = d.SampleDesc.Count = 1;
    d.Format = DXGI_FORMAT_NV12;
    d.BindFlags = D3D11_BIND_RENDER_TARGET;
    ComPtr<ID3D11Texture2D> nv;
    ComPtr<IMFSample> pooled;
    ComPtr<IMFMediaBuffer> buffer;
    if (pool && SUCCEEDED(pool->AllocateSample(&pooled))) {
      ComPtr<IMFDXGIBuffer> dx;
      D3D11_TEXTURE2D_DESC desc = {};
      if (SUCCEEDED(pooled->GetBufferByIndex(0, &buffer)) && SUCCEEDED(buffer.As(&dx)) &&
          SUCCEEDED(dx->GetResource(IID_PPV_ARGS(&nv))))
        nv->GetDesc(&desc);
      if (desc.ArraySize != 1 || desc.Width != w || desc.Height != h ||
          desc.Format != DXGI_FORMAT_NV12 || !(desc.BindFlags & D3D11_BIND_RENDER_TARGET)) {
        nv.Reset();
        buffer.Reset();
        pooled.Reset();
        pool.Reset();
      }
    }
    // The CPU path copies out before returning. Hardware MFTs may retain the input.
    if (!events && softwareSurface)
      nv = softwareSurface;
    else if (!nv) {
      check(cap->device->CreateTexture2D(&d, nullptr, &nv), "NV12 surface");
      if (!events) softwareSurface = nv;
    }
    processor.convert(frame, 0, nv.Get());
    if (events) {
      if (!pooled)
        check(MFCreateDXGISurfaceBuffer(__uuidof(ID3D11Texture2D), nv.Get(), 0, FALSE, &buffer),
              "Wrap GPU texture");
      buffer->SetCurrentLength(w * h * 3 / 2);
    } else {
      d.Usage = D3D11_USAGE_STAGING;
      d.BindFlags = 0;
      d.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
      if (!staging)
        check(cap->device->CreateTexture2D(&d, nullptr, &staging), "Software encoder staging");
      cap->context->CopyResource(staging.Get(), nv.Get());
      buffer = memory(w * h * 3 / 2);
      D3D11_MAPPED_SUBRESOURCE map = {};
      check(cap->context->Map(staging.Get(), 0, D3D11_MAP_READ, 0, &map), "Read NV12");
      BYTE *p = nullptr;
      check(buffer->Lock(&p, nullptr, nullptr), "NV12 memory");
      for (unsigned i = 0; i < h * 3 / 2; i++)
        memcpy(p + w * i, (BYTE *)map.pData + map.RowPitch * i, w);
      buffer->Unlock();
      buffer->SetCurrentLength(w * h * 3 / 2);
      cap->context->Unmap(staging.Get(), 0);
    }
    waitEvent(true);
    if (key)
      set(CODECAPI_AVEncVideoForceKeyFrame, TRUE);
    if (pooled)
      submit(pooled.Get());
    else
      push(buffer.Get());
    waitEvent(false);
    ComPtr<IMFSample> result;
    auto hr = pull(result);
    if (hr == MF_E_TRANSFORM_NEED_MORE_INPUT)
      return;
    check(hr, "Read H.264");
    ComPtr<IMFMediaBuffer> data;
    check(result->ConvertToContiguousBuffer(&data), "H.264 output");
    BYTE *p;
    DWORD n;
    check(data->Lock(&p, nullptr, &n), "Read bitstream");
    bytes.assign(p, p + n);
    data->Unlock();
    if (headers.empty()) {
      ComPtr<IMFMediaType> type;
      UINT32 size;
      if (SUCCEEDED(mft->GetOutputCurrentType(output, &type)) &&
          SUCCEEDED(type->GetBlobSize(MF_MT_MPEG_SEQUENCE_HEADER, &size)) && size) {
        headers.resize(size);
        type->GetBlob(MF_MT_MPEG_SEQUENCE_HEADER, headers.data(), size, nullptr);
      }
    }
    if ((key || MFGetAttributeUINT32(result.Get(), MFSampleExtension_CleanPoint, 0)) && !headers.empty() &&
        headers[0] == 0)
      bytes.insert(bytes.begin(), headers.begin(), headers.end());
  }
};
extern "C" Encoder *pd_encoder(Capture *c) {
  try {
    auto e = make_unique<Encoder>();
    e->open(c);
    return e.release();
  } catch (const exception &e) {
    problem = e.what();
    return nullptr;
  }
}
extern "C" void pd_bitrate(Encoder *e, unsigned bits) {
  e->set(CODECAPI_AVEncCommonMeanBitRate, bits);
}
extern "C" int pd_encode(Encoder *e, ID3D11Texture2D *t, bool key, const BYTE **data) {
  try {
    try {
      e->encode(t, key);
    } catch (const exception &) {
      if (!e->events)
        throw;
      e->software();
      e->encode(t, true);
    }
    *data = e->bytes.data();
    return int(e->bytes.size());
  } catch (const exception &x) {
    problem = x.what();
    return -1;
  }
}
extern "C" void pd_encoder_free(Encoder *e) { delete e; }
struct Decoded {
  ComPtr<ID3D11Texture2D> texture;
  UINT slice = 0;
};
struct Decoder : Transform {
  Decoded frame;
  ComPtr<IMFSample> retained;
  void outputType() {
    for (DWORD i = 0;; i++) {
      ComPtr<IMFMediaType> type;
      check(mft->GetOutputAvailableType(output, i, &type), "No NV12 decoder output");
      GUID sub = {};
      type->GetGUID(MF_MT_SUBTYPE, &sub);
      if (sub == MFVideoFormat_NV12) {
        check(mft->SetOutputType(output, type.Get(), 0), "Select NV12");
        return;
      }
    }
  }
  void open(ID3D11Device *gpu, unsigned hz) {
    check(CoCreateInstance(CLSID_CMSH264DecoderMFT, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&mft)),
          "No H.264 decoder");
    setup(gpu, hz);
    ComPtr<IMFMediaType> t;
    check(MFCreateMediaType(&t), "Decoder type");
    t->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video);
    t->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_H264);
    check(mft->SetInputType(input, t.Get(), 0), "Decoder input");
    outputType();
    start();
  }
  int decode(const BYTE *data, int n) {
    retained.Reset();
    frame.texture.Reset();
    auto b = memory(n);
    BYTE *p;
    check(b->Lock(&p, nullptr, nullptr), "Bitstream input");
    memcpy(p, data, n);
    b->Unlock();
    b->SetCurrentLength(n);
    push(b.Get());
    auto hr = pull(retained);
    if (hr == MF_E_TRANSFORM_STREAM_CHANGE) {
      retained.Reset();
      outputType();
      hr = pull(retained);
    }
    if (hr == MF_E_TRANSFORM_NEED_MORE_INPUT)
      return 0;
    check(hr, "Decode H.264");
    ComPtr<IMFMediaBuffer> buffer;
    check(retained->GetBufferByIndex(0, &buffer), "Decoded buffer");
    ComPtr<IMFDXGIBuffer> dx;
    check(buffer.As(&dx), "Hardware H.264 decoding unavailable");
    check(dx->GetResource(IID_PPV_ARGS(&frame.texture)), "Decoded texture");
    dx->GetSubresourceIndex(&frame.slice);
    return 1;
  }
};
extern "C" Decoder *pd_decoder(ID3D11Device *device, unsigned hz) {
  try {
    auto d = make_unique<Decoder>();
    d->open(device, hz);
    return d.release();
  } catch (const exception &x) {
    problem = x.what();
    return nullptr;
  }
}
extern "C" int pd_decode(Decoder *d, const BYTE *data, int n, void **t) {
  try {
    *t = &d->frame;
    return d->decode(data, n);
  } catch (const exception &x) {
    problem = x.what();
    return -1;
  }
}
extern "C" void pd_decoder_free(Decoder *d) { delete d; }
