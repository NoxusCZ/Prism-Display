#import <AppKit/AppKit.h>
#import <IOKit/pwr_mgt/IOPMLib.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <VideoToolbox/VideoToolbox.h>
#import <CoreImage/CoreImage.h>
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>
#include <memory>
#include <cstring>
#include <vector>
#include <string>
#include <stdexcept>
#include <atomic>
using namespace std;
struct Bounds {
  int x, y, w, h;
};
static thread_local string problem;
extern "C" const char *pd_error() { return problem.c_str(); }
extern "C" IOReturn pd_prevent_display_sleep(IOPMAssertionID *idOut) {
  return IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleDisplaySleep,
                                     kIOPMAssertionLevelOn,
                                     CFSTR("PrismDisplay active screen sharing"), idOut);
}
extern "C" bool pd_display_request_active(IOPMAssertionID assertion) {
  CFDictionaryRef properties = IOPMAssertionCopyProperties(assertion);
  if (!properties)
    return false;
  auto level = static_cast<CFNumberRef>(CFDictionaryGetValue(properties, kIOPMAssertionLevelKey));
  int value = 0;
  bool active = level && CFGetTypeID(level) == CFNumberGetTypeID() &&
                CFNumberGetValue(level, kCFNumberIntType, &value) && value == kIOPMAssertionLevelOn;
  CFRelease(properties);
  return active;
}
extern "C" IOReturn pd_refresh_playback(IOPMAssertionID *activity) {
  // Do not turn a sleeping panel back on. macOS owns the lock and sleep policy.
  if (CGDisplayIsAsleep(CGMainDisplayID()))
    return kIOReturnSuccess;
  return IOPMAssertionDeclareUserActivity(CFSTR("PrismDisplay active playback"),
                                         kIOPMUserActiveLocal, activity);
}
@interface PDDescriptor : NSObject
@property unsigned vendorID;
@property unsigned productID;
@property unsigned serialNum;
@property unsigned serialNumber;
@property unsigned maxPixelsWide;
@property unsigned maxPixelsHigh;
@property(strong) NSString *name;
@property CGSize sizeInMillimeters;
@property CGPoint redPrimary;
@property CGPoint bluePrimary;
@property CGPoint greenPrimary;
@property CGPoint whitePoint;
@property(strong) dispatch_queue_t queue;
@end
@interface PDMode : NSObject
- (instancetype)initWithWidth:(unsigned)w height:(unsigned)h refreshRate:(double)r;
@end
@interface PDSettings : NSObject
@property unsigned hiDPI;
@property(copy) NSArray *modes;
@end
@interface PDDisplay : NSObject
- (instancetype)initWithDescriptor:(PDDescriptor *)desc;
- (BOOL)applySettings:(PDSettings *)settings;
@property(readonly) CGDirectDisplayID displayID;
@end
@interface PDFrames : NSObject <SCStreamOutput, SCStreamDelegate> {
@public
  CVPixelBufferRef latest;
  dispatch_semaphore_t ready;
  BOOL failed;
}
@end
@implementation PDFrames
- (instancetype)init {
  if ((self = [super init]))
    ready = dispatch_semaphore_create(0);
  return self;
}
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
  @synchronized(self) {
    failed = YES;
    dispatch_semaphore_signal(ready);
  }
}
- (void)stream:(SCStream *)stream
    didOutputSampleBuffer:(CMSampleBufferRef)sample
                   ofType:(SCStreamOutputType)t {
  auto image = CMSampleBufferGetImageBuffer(sample);
  if (!image || !CMSampleBufferDataIsReady(sample))
    return;
  @synchronized(self) {
    if (latest)
      CVPixelBufferRelease(latest);
    else
      dispatch_semaphore_signal(ready);
    latest = CVPixelBufferRetain(image);
  }
}
- (void)dealloc {
  if (latest)
    CVPixelBufferRelease(latest);
}
@end
struct Capture {
  PDDisplay *display = nil;
  SCStream *stream = nil;
  PDFrames *frames = [PDFrames new];
  CVPixelBufferRef current = nullptr;
  unsigned width, height, hz;
  ~Capture() {
    if (current)
      CVPixelBufferRelease(current);
    [stream stopCaptureWithCompletionHandler:nil];
  }
};
extern "C" Capture *pd_open(bool extend, unsigned w, unsigned h, unsigned hz, bool retina, int x, int y,
                            Bounds *b) {
  @autoreleasepool {
    auto c = make_unique<Capture>();
    c->width = w;
    c->height = h;
    c->hz = hz;
    auto idScreen = CGMainDisplayID();
    if (!CGPreflightScreenCaptureAccess() && !CGRequestScreenCaptureAccess()) {
      problem = "Enable Screen Recording in System Settings, then relaunch PrismDisplay.";
      return nullptr;
    }
    if (extend) {
      auto main = CGDisplayBounds(idScreen);
      PDDescriptor *d = [NSClassFromString(@"CGVirtualDisplayDescriptor") new];
      d.name = @"PrismDisplay";
      d.vendorID = 0x5052;
      d.productID = 1;
      d.serialNum = 503;
      d.serialNumber = 503;
      d.maxPixelsWide = w;
      d.maxPixelsHigh = h;
      d.queue = dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0);
      d.sizeInMillimeters = CGSizeMake(w * .23, h * .23);
      d.redPrimary = CGPointMake(.64, .33);
      d.greenPrimary = CGPointMake(.30, .60);
      d.bluePrimary = CGPointMake(.15, .06);
      d.whitePoint = CGPointMake(.3127, .329);
      c->display = [(PDDisplay *)[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
      PDSettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
      s.hiDPI = retina;
      unsigned dw = retina ? w / 2 : w, dh = retina ? h / 2 : h;
      PDMode *mode = [(PDMode *)[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:dw
                                                                                          height:dh
                                                                                     refreshRate:hz];
      if (!mode || !c->display || !s) {
        problem = "Virtual displays unavailable on this macOS release.";
        return nullptr;
      }
      s.modes = @[ mode ];
      if (![c->display applySettings:s]) {
        problem = "macOS rejected this display mode.";
        return nullptr;
      }
      idScreen = c->display.displayID;
      CGDisplayConfigRef conf = nullptr;
      if (CGBeginDisplayConfiguration(&conf) != kCGErrorSuccess) {
        problem = "Cannot configure displays";
        return nullptr;
      }
      CGConfigureDisplayMirrorOfDisplay(conf, idScreen, kCGNullDirectDisplay);
      CGConfigureDisplayOrigin(conf, idScreen, x < 0 ? -int(dw) : x * main.size.width,
                               y < 0 ? -int(dh) : y * main.size.height);
      if (CGCompleteDisplayConfiguration(conf, kCGConfigureForSession) != kCGErrorSuccess) {
        problem = "Cannot position display";
        return nullptr;
      }
    }
    auto r = CGDisplayBounds(idScreen);
    *b = {int(r.origin.x), int(r.origin.y), int(r.size.width), int(r.size.height)};
    __block SCDisplay *screen = nil;
    auto ready = dispatch_semaphore_create(0);
    [SCShareableContent
        getShareableContentExcludingDesktopWindows:NO
                               onScreenWindowsOnly:NO
                                 completionHandler:^(SCShareableContent *content, NSError *error) {
                                   for (SCDisplay *candidate in content.displays)
                                     if (candidate.displayID == idScreen)
                                       screen = candidate;
                                   dispatch_semaphore_signal(ready);
                                 }];
    if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 4 * NSEC_PER_SEC)) || !screen) {
      problem = "ScreenCaptureKit could not find this display.";
      return nullptr;
    }
    SCContentFilter *filter = [[SCContentFilter alloc] initWithDisplay:screen excludingWindows:@[]];
    SCStreamConfiguration *cfg = [SCStreamConfiguration new];
    cfg.width = w;
    cfg.height = h;
    cfg.showsCursor = YES;
    cfg.capturesAudio = NO;
    cfg.queueDepth = 3;
    cfg.pixelFormat = kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange;
    cfg.minimumFrameInterval = CMTimeMake(1, hz);
    c->stream = [[SCStream alloc] initWithFilter:filter configuration:cfg delegate:c->frames];
    NSError *error = nil;
    if (![c->stream addStreamOutput:c->frames
                               type:SCStreamOutputTypeScreen
                 sampleHandlerQueue:dispatch_queue_create("com.prism.capture", DISPATCH_QUEUE_SERIAL)
                              error:&error]) {
      problem = "Cannot register screen capture";
      return nullptr;
    }
    __block BOOL ok = NO;
    [c->stream startCaptureWithCompletionHandler:^(NSError *e) {
      ok = e == nil;
      dispatch_semaphore_signal(ready);
    }];
    if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 4 * NSEC_PER_SEC)) || !ok) {
      problem = "Cannot start recording the display.";
      return nullptr;
    }
    return c.release();
  }
}
extern "C" void pd_close(Capture *c) {
  @autoreleasepool {
    delete c;
  }
}
extern "C" int pd_next(Capture *c, unsigned ms, void **texture) {
  if (dispatch_semaphore_wait(c->frames->ready,
                              dispatch_time(DISPATCH_TIME_NOW, int64_t(ms) * NSEC_PER_MSEC))) {
    if (!ms && c->current) {
      *texture = c->current;
      return 2;
    }
    return 0;
  }
  @synchronized(c->frames) {
    if (c->frames->failed) {
      problem = "Screen capture ended.";
      return -1;
    }
    if (c->current)
      CVPixelBufferRelease(c->current);
    *texture = c->current = c->frames->latest;
    c->frames->latest = nullptr;
    return c->current ? 1 : 0;
  }
}

#include "../codec/macos_vt.hpp"
#include "../renderer/macos_metal.hpp"
