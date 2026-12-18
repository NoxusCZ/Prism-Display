struct Surface {
  HWND view = nullptr;
  unsigned width = 0, height = 0;
  Processor proc;
  ComPtr<IDXGISwapChain1> chain;
  ComPtr<ID3D11Device> device;
  ComPtr<ID3D11DeviceContext> context;
  void open(HWND window, unsigned w, unsigned h) {
    view = window;
    width = w;
    height = h;
    check(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr,
                            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, nullptr, 0,
                            D3D11_SDK_VERSION, &device, nullptr, &context),
          "Create playback device");
    ComPtr<ID3D11Multithread> mt;
    if (SUCCEEDED(context.As(&mt)))
      mt->SetMultithreadProtected(TRUE);
    ComPtr<IDXGIDevice1> dx;
    check(device.As(&dx), "DXGI");
    dx->SetMaximumFrameLatency(1);
    ComPtr<IDXGIAdapter> adapter;
    check(dx->GetAdapter(&adapter), "GPU adapter");
    ComPtr<IDXGIFactory2> factory;
    check(adapter->GetParent(IID_PPV_ARGS(&factory)), "Swap chain factory");
    DXGI_SWAP_CHAIN_DESC1 d = {};
    d.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    d.SampleDesc.Count = 1;
    d.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    d.BufferCount = 2;
    d.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    check(factory->CreateSwapChainForHwnd(device.Get(), view, &d, nullptr, nullptr, &chain),
          "Attach GPU surface");
    factory->MakeWindowAssociation(view, DXGI_MWA_NO_ALT_ENTER);
  }
  void draw(Decoded *video) {
    RECT r = {};
    GetClientRect(view, &r);
    if (!r.right || !r.bottom)
      return;
    DXGI_SWAP_CHAIN_DESC1 d = {};
    chain->GetDesc1(&d);
    if (d.Width != UINT(r.right) || d.Height != UINT(r.bottom))
      check(chain->ResizeBuffers(0, r.right, r.bottom, DXGI_FORMAT_UNKNOWN, 0), "Resize video");
    ComPtr<ID3D11Texture2D> back;
    check(chain->GetBuffer(0, IID_PPV_ARGS(&back)), "Swap chain buffer");
    double scale = min(double(r.right) / width, double(r.bottom) / height);
    LONG x = LONG((r.right - width * scale) / 2), y = LONG((r.bottom - height * scale) / 2);
    RECT target = {x, y, r.right - x, r.bottom - y};
    proc.convert(video->texture.Get(), video->slice, back.Get(), &target);
    auto hr = chain->Present(0, DXGI_PRESENT_DO_NOT_WAIT);
    if (hr != DXGI_ERROR_WAS_STILL_DRAWING)
      check(hr, "Present frame");
  }
};
extern "C" Surface *pd_surface(HWND view, unsigned w, unsigned h) {
  try {
    auto s = make_unique<Surface>();
    s->open(view, w, h);
    return s.release();
  } catch (const exception &e) {
    problem = e.what();
    return nullptr;
  }
}
extern "C" ID3D11Device *pd_device(Surface *s) { return s->device.Get(); }
extern "C" bool pd_present(Surface *s, Decoded *t) {
  try {
    s->draw(t);
    return true;
  } catch (const exception &e) {
    problem = e.what();
    return false;
  }
}
extern "C" void pd_surface_free(Surface *s) { delete s; }
extern "C" bool pd_smoke(const BYTE *data, int n) {
  HWND wnd = CreateWindowExW(0, L"STATIC", L"", WS_POPUP, 0, 0, 640, 360, nullptr, nullptr,
                             GetModuleHandleW(nullptr), nullptr);
  bool ok = false;
  try {
    Surface s;
    s.open(wnd, 1920, 1080);
    Decoder d;
    d.open(s.device.Get(), 60);
    for (int i = 0; i < 5; i++) {
      if (d.decode(data, n)) {
        s.draw(&d.frame);
        ok = true;
      }
    }
    if (!ok)
      problem = "No GPU frames decoded";
  } catch (const exception &e) {
    problem = e.what();
  }
  DestroyWindow(wnd);
  return ok;
}
