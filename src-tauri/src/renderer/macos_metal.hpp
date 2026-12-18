struct Surface {
  CAMetalLayer *layer = nil;
  id<MTLDevice> device = nil;
  id<MTLCommandQueue> queue = nil;
  CIContext *ci = nil;
  CVMetalTextureCacheRef cache = nullptr;
  ~Surface() {
    if (cache)
      CFRelease(cache);
    CAMetalLayer *old = layer;
    dispatch_async(dispatch_get_main_queue(), ^{
      [old removeFromSuperlayer];
    });
  }
};
extern "C" Surface *pd_surface(void *view, unsigned, unsigned) {
  @autoreleasepool {
    auto s = make_unique<Surface>();
    s->device = MTLCreateSystemDefaultDevice();
    if (!s->device ||
        CVMetalTextureCacheCreate(nullptr, nullptr, s->device, nullptr, &s->cache) != kCVReturnSuccess) {
      problem = "Metal unavailable.";
      return nullptr;
    }
    s->queue = [s->device newCommandQueue];
    s->ci = [CIContext contextWithMTLDevice:s->device];
    auto ptr = s.get();
    dispatch_sync(dispatch_get_main_queue(), ^{
      NSView *v = (__bridge NSView *)view;
      v.wantsLayer = YES;
      CAMetalLayer *layer = [CAMetalLayer layer];
      ptr->layer = layer;
      layer.device = ptr->device;
      layer.pixelFormat = MTLPixelFormatBGRA8Unorm;
      layer.framebufferOnly = NO;
      layer.frame = v.bounds;
      layer.contentsScale = v.window.backingScaleFactor;
      layer.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
      [v.layer insertSublayer:layer atIndex:0];
    });
    return s.release();
  }
}
extern "C" void *pd_device(Surface *s) { return (__bridge void *)s->device; }
extern "C" bool pd_present(Surface *s, CVPixelBufferRef frame) {
  @autoreleasepool {
    id<CAMetalDrawable> drawable = [s->layer nextDrawable];
    if (!drawable)
      return true;
    auto pixels = drawable.texture;
    CGRect output = CGRectMake(0, 0, pixels.width, pixels.height);
    CVMetalTextureRef luma = nullptr;
    if (CVMetalTextureCacheCreateTextureFromImage(
            nullptr, s->cache, frame, nullptr, MTLPixelFormatR8Unorm, CVPixelBufferGetWidthOfPlane(frame, 0),
            CVPixelBufferGetHeightOfPlane(frame, 0), 0, &luma) != kCVReturnSuccess) {
      problem = "Metal could not import the decoded surface.";
      return false;
    }
    CIImage *img = [CIImage imageWithCVPixelBuffer:frame];
    auto size = img.extent.size;
    double scale = MIN(output.size.width / size.width, output.size.height / size.height);
    img = [img imageByApplyingTransform:CGAffineTransformMake(
                                            scale, 0, 0, scale, (output.size.width - size.width * scale) * .5,
                                            (output.size.height - size.height * scale) * .5)];
    img = [img imageByCompositingOverImage:[CIImage imageWithColor:[CIColor blackColor]]];
    auto cmd = [s->queue commandBuffer];
    CGColorSpaceRef color = CGColorSpaceCreateDeviceRGB();
    [s->ci render:img toMTLTexture:pixels commandBuffer:cmd bounds:output colorSpace:color];
    CGColorSpaceRelease(color);
    [cmd presentDrawable:drawable];
    [cmd commit];
    CFRelease(luma);
    return true;
  }
}
extern "C" void pd_surface_free(Surface *s) { delete s; }
