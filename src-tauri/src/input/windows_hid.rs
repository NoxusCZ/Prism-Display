use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
fn send(i: INPUT) {
    unsafe {
        SendInput(&[i], std::mem::size_of::<INPUT>() as i32);
    }
}
fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32, dx: i32, dy: i32) {
    send(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data as u32,
                dwFlags: flags,
                ..Default::default()
            },
        },
    })
}
pub fn motion((x, y): (i32, i32), _: Option<u8>) {
    let axis = |pos: i32, offset, length| unsafe {
        (((pos - GetSystemMetrics(offset)) as i64 * 65536 + 32768)
            / GetSystemMetrics(length).max(1) as i64)
            .clamp(0, 65535) as i32
    };
    mouse(
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        0,
        axis(x, SM_XVIRTUALSCREEN, SM_CXVIRTUALSCREEN),
        axis(y, SM_YVIRTUALSCREEN, SM_CYVIRTUALSCREEN),
    )
}
pub fn click(p: (i32, i32), b: u8, down: bool) {
    motion(p, None);
    mouse(
        match (b, down) {
            (0, true) => MOUSEEVENTF_LEFTDOWN,
            (0, false) => MOUSEEVENTF_LEFTUP,
            (1, true) => MOUSEEVENTF_MIDDLEDOWN,
            (1, false) => MOUSEEVENTF_MIDDLEUP,
            (_, true) => MOUSEEVENTF_RIGHTDOWN,
            _ => MOUSEEVENTF_RIGHTUP,
        },
        0,
        0,
        0,
    )
}
pub fn scroll(x: i32, y: i32) {
    if y != 0 {
        mouse(MOUSEEVENTF_WHEEL, -y, 0, 0)
    }
    if x != 0 {
        mouse(MOUSEEVENTF_HWHEEL, x, 0, 0)
    }
}
fn unicode_inputs(value: char) -> Vec<INPUT> {
    let mut inputs = Vec::with_capacity(4);
    for &unit in value.encode_utf16(&mut [0; 2]).iter() {
        for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wScan: unit,
                        dwFlags: flags,
                        ..Default::default()
                    },
                },
            });
        }
    }
    inputs
}

pub fn text(value: char) {
    let inputs = unicode_inputs(value);
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn virtual_key(code: &str) -> Option<u16> {
    let k = match code {
        "ControlLeft" | "CommandLeft" => 162,
        "ControlRight" | "CommandRight" => 163,
        "ShiftLeft" => 160,
        "ShiftRight" => 161,
        "MetaLeft" => 91,
        "MetaRight" => 92,
        "AltLeft" => 164,
        "AltRight" => 165,
        "Escape" => 27,
        "Tab" => 9,
        "Space" => 32,
        "Backspace" => 8,
        "Delete" => 46,
        "Enter" => 13,
        "ArrowLeft" => 37,
        "ArrowUp" => 38,
        "ArrowRight" => 39,
        "ArrowDown" => 40,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "Semicolon" => 186,
        "Equal" => 187,
        "Comma" => 188,
        "Minus" => 189,
        "Period" => 190,
        "Slash" => 191,
        "Backquote" => 192,
        "BracketLeft" => 219,
        "Backslash" => 220,
        "BracketRight" => 221,
        "Quote" => 222,
        _ => {
            if let Some(n) = code
                .strip_prefix('F')
                .and_then(|n| n.parse::<u16>().ok())
                .filter(|n| (1..=12).contains(n))
            {
                111 + n
            } else if let Some([c]) = code
                .strip_prefix("Key")
                .or_else(|| code.strip_prefix("Digit"))
                .map(str::as_bytes)
                .filter(|v| v.len() == 1 && v[0].is_ascii_alphanumeric())
            {
                *c as u16
            } else {
                return None;
            }
        }
    };
    Some(k)
}
pub fn key(code: &str, down: bool) {
    let Some(k) = virtual_key(code) else {
        return;
    };
    let mut flags = if down {
        KEYBD_EVENT_FLAGS(0)
    } else {
        KEYEVENTF_KEYUP
    };
    if matches!(k, 33..=40 | 46 | 163 | 165) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    send(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(k),
                dwFlags: flags,
                ..Default::default()
            },
        },
    })
}

#[test]
fn mac_typing_and_shortcuts() {
    assert_eq!(virtual_key("CommandLeft"), Some(VK_LCONTROL.0));
    assert_eq!(virtual_key("KeyT"), Some(0x54));
    for value in ['a', 'Š', '+', '😀'] {
        let inputs = unicode_inputs(value);
        assert_eq!(inputs.len(), 2 * value.len_utf16());
        for (pair, unit) in inputs
            .as_chunks::<2>()
            .0
            .iter()
            .zip(value.encode_utf16(&mut [0; 2]).iter())
        {
            let [down, up] = unsafe { [pair[0].Anonymous.ki, pair[1].Anonymous.ki] };
            assert_eq!(down.wVk.0, 0);
            assert_eq!((down.wScan, up.wScan), (*unit, *unit));
            assert_eq!(down.dwFlags, KEYEVENTF_UNICODE);
            assert_eq!(up.dwFlags, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
        }
    }
}
