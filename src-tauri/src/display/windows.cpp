#define NOMINMAX
#include <windows.h>
#include <cfgmgr32.h>
#include <d3d11_4.h>
#include <dxgi1_3.h>
#include <wrl/client.h>
#include <atomic>
#include <memory>
#include <thread>
#include <string>
#include <vector>
#include <algorithm>
#include <stdexcept>
using Microsoft::WRL::ComPtr;
#include <mfapi.h>
#include <mfidl.h>
#include <mferror.h>
#include <mftransform.h>
#include <codecapi.h>
#include <wmcodecdsp.h>
using namespace std;
struct Bounds {
  int x, y, w, h;
};
static thread_local string problem;
extern "C" const char *pd_error() { return problem.c_str(); }
static void check(HRESULT hr, const char *why) {
  if (FAILED(hr)) {
    char code[24];
    sprintf_s(code, " (0x%08lX)", (unsigned long)hr);
    throw runtime_error(string(why) + code);
  }
}
struct Lease {
  HANDLE file = INVALID_HANDLE_VALUE;
  int id = -1;
  atomic<bool> alive{false};
  thread ping;
  int call(DWORD code, int index = 0) {
    BYTE data[32] = {BYTE(index >> 8), BYTE(index)};
    DWORD n = 0, value = 0;
    if (!DeviceIoControl(file, code, data, sizeof(data), &value, sizeof(value), &n, nullptr))
      return -1;
    return (int)value;
  }
  void add() {
    GUID g = {0x00b41627, 0x04c4, 0x429e, {0xa2, 0x6e, 0x02, 0x65, 0xcf, 0x50, 0xc8, 0xfa}};
    ULONG size = 0;
    CM_Get_Device_Interface_List_SizeW(&size, &g, nullptr, CM_GET_DEVICE_INTERFACE_LIST_PRESENT);
    vector<wchar_t> path(size);
    if (size < 2 || CM_Get_Device_Interface_ListW(&g, nullptr, path.data(), size,
                                                  CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS)
      throw runtime_error(
          "Install the Parsec Virtual Display Driver on this PC to extend, or choose Mirror.");
    file = CreateFileW(path.data(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr,
                       OPEN_EXISTING, 0, nullptr);
    if (file == INVALID_HANDLE_VALUE || (id = call(0x22e004)) < 0)
      throw runtime_error("Parsec VDD could not add a display. Check driver access and available slots.");
    alive = true;
    ping = thread([this] {
      while (alive) {
        call(0x22a00c);
        Sleep(65);
      }
    });
  }
  ~Lease() {
    alive = false;
    if (ping.joinable())
      ping.join();
    if (id >= 0)
      call(0x22a008, id);
    if (file != INVALID_HANDLE_VALUE)
      CloseHandle(file);
  }
};
struct Screen {
  wstring name;
  DEVMODEW mode;
  bool primary;
  bool parsec;
};
static vector<Screen> screens() {
  vector<Screen> result;
  DISPLAY_DEVICEW d = {};
  d.cb = sizeof(d);
  for (DWORD i = 0; EnumDisplayDevicesW(nullptr, i, &d, 0); ++i) {
    DEVMODEW m = {};
    m.dmSize = sizeof(m);
    if (!(d.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) ||
        !EnumDisplaySettingsW(d.DeviceName, ENUM_CURRENT_SETTINGS, &m))
      continue;
    DISPLAY_DEVICEW monitor = {};
    monitor.cb = sizeof(monitor);
    EnumDisplayDevicesW(d.DeviceName, 0, &monitor, 0);
    bool virtualHead = wcsstr(monitor.DeviceID, L"PSCCDD") || wcsstr(d.DeviceString, L"Parsec");
    result.push_back({d.DeviceName, m, (d.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0, virtualHead});
  }
  return result;
}
struct Capture {
  Lease lease;
  ComPtr<ID3D11Device> device;
  ComPtr<ID3D11DeviceContext> context;
  ComPtr<IDXGIOutputDuplication> dup;
  ComPtr<ID3D11Texture2D> texture;
  ULONGLONG updated = 0;
  float pointer[2] = {-1, -1};
  bool acquired = false;
  unsigned width, height, hz;
  ~Capture() {
    if (acquired)
      dup->ReleaseFrame();
  }
  void open(bool extend, unsigned w, unsigned h, unsigned rate, int x, int y, Bounds &b) {
    width = w;
    height = h;
    hz = rate;
    auto list = screens();
    auto p = find_if(list.begin(), list.end(), [](auto &s) { return s.primary; });
    if (p == list.end())
      throw runtime_error("No active desktop found.");
    Screen target = *p;
    if (extend) {
      lease.add();
      bool found = false;
      for (int i = 0; i < 60 && !found; ++i) {
        Sleep(75);
        for (auto &s : screens())
          if (s.parsec && !s.primary &&
              none_of(list.begin(), list.end(), [&](auto &old) { return old.name == s.name; })) {
            target = s;
            found = true;
            break;
          }
      }
      if (!found)
        throw runtime_error(
            "Windows did not activate an extended Parsec display. Check Windows display settings.");
      auto &m = target.mode;
      m.dmFields = DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
      m.dmPelsWidth = w;
      m.dmPelsHeight = h;
      m.dmDisplayFrequency = rate;
      m.dmPosition.x = x < 0 ? -int(w) : x * int(p->mode.dmPelsWidth);
      m.dmPosition.y = y < 0 ? -int(h) : y * int(p->mode.dmPelsHeight);
      if (ChangeDisplaySettingsExW(target.name.c_str(), &m, nullptr, 0, nullptr) != DISP_CHANGE_SUCCESSFUL)
        throw runtime_error("This display mode is unavailable in Parsec VDD. Try 1920 × 1080 at 60 Hz.");
      Sleep(250);
    }
    ComPtr<IDXGIFactory1> factory;
    check(CreateDXGIFactory1(IID_PPV_ARGS(&factory)), "Cannot enumerate graphics adapters");
    ComPtr<IDXGIAdapter1> adapter;
    for (UINT i = 0; SUCCEEDED(factory->EnumAdapters1(i, adapter.ReleaseAndGetAddressOf())); i++) {
      ComPtr<IDXGIOutput> out;
      for (UINT j = 0; SUCCEEDED(adapter->EnumOutputs(j, out.ReleaseAndGetAddressOf())); j++) {
        DXGI_OUTPUT_DESC d = {};
        out->GetDesc(&d);
        if (!d.AttachedToDesktop || target.name != d.DeviceName)
          continue;
        auto r = d.DesktopCoordinates;
        b = {r.left, r.top, r.right - r.left, r.bottom - r.top};
        if (d.Rotation != DXGI_MODE_ROTATION_IDENTITY && d.Rotation != DXGI_MODE_ROTATION_UNSPECIFIED)
          throw runtime_error("Use landscape orientation for desktop capture.");
        check(D3D11CreateDevice(adapter.Get(), D3D_DRIVER_TYPE_UNKNOWN, nullptr,
                                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, nullptr,
                                0, D3D11_SDK_VERSION, &device, nullptr, &context),
              "Cannot start D3D11");
        ComPtr<ID3D11Multithread> mt;
        if (SUCCEEDED(context.As(&mt)))
          mt->SetMultithreadProtected(TRUE);
        ComPtr<IDXGIOutput1> output;
        check(out.As(&output), "Desktop duplication unavailable");
        check(output->DuplicateOutput(device.Get(), &dup), "Cannot capture this desktop");
        return;
      }
    }
    throw runtime_error("The selected desktop is not exposed by DXGI.");
  }
};
extern "C" Capture *pd_open(bool extend, unsigned w, unsigned h, unsigned hz, bool, int x, int y, Bounds *b) {
  try {
    auto c = make_unique<Capture>();
    c->open(extend, w, h, hz, x, y, *b);
    return c.release();
  } catch (const exception &e) {
    problem = e.what();
    return nullptr;
  }
}
extern "C" void pd_close(Capture *c) { delete c; }
extern "C" int pd_next(Capture *c, unsigned ms, void **texture) {
  try {
    if (c->acquired) {
      c->dup->ReleaseFrame();
      c->acquired = false;
    }
    DXGI_OUTDUPL_FRAME_INFO info = {};
    ComPtr<IDXGIResource> res;
    HRESULT hr = c->dup->AcquireNextFrame(ms, &info, &res);
    if (hr == DXGI_ERROR_WAIT_TIMEOUT) {
      // A zero timeout samples the latest GPU snapshot at a fixed presentation deadline.
      if (!c->texture || (ms && GetTickCount64() - c->updated < 250))
        return 0;
      *texture = c->texture.Get();
      c->updated = GetTickCount64();
      return 2;
    }
    check(hr, "Desktop changed. Reconnect to resume");
    c->acquired = true;
    ComPtr<ID3D11Texture2D> source;
    check(res.As(&source), "No desktop texture");
    if (!c->texture) {
      D3D11_TEXTURE2D_DESC desc = {};
      source->GetDesc(&desc);
      desc.MiscFlags = 0;
      desc.BindFlags = D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET;
      check(c->device->CreateTexture2D(&desc, nullptr, &c->texture), "Desktop snapshot");
    }
    if (info.LastMouseUpdateTime.QuadPart) {
      D3D11_TEXTURE2D_DESC desc = {};
      source->GetDesc(&desc);
      c->pointer[0] =
          info.PointerPosition.Visible ? float(info.PointerPosition.Position.x) / desc.Width : -1.f;
      c->pointer[1] =
          info.PointerPosition.Visible ? float(info.PointerPosition.Position.y) / desc.Height : -1.f;
    }
    c->context->CopyResource(c->texture.Get(), source.Get());
    c->updated = GetTickCount64();
    *texture = c->texture.Get();
    return 1;
  } catch (const exception &e) {
    problem = e.what();
    return -1;
  }
}

extern "C" void pd_pointer(Capture *c, float *xy) {
  xy[0] = c->pointer[0];
  xy[1] = c->pointer[1];
}
#include "../codec/windows_mf.hpp"
#include "../renderer/windows_d3d11.hpp"
