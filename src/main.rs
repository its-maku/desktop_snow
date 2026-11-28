#![windows_subsystem = "windows"]

use rand::Rng;
use std::cell::RefCell;
use std::time::Instant;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, Ellipse, EndPaint, FillRect, GetStockObject, InvalidateRect, NULL_PEN,
    PAINTSTRUCT, PS_SOLID, Polygon, RoundRect, SRCCOPY, SelectObject, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F12};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetMessageW, GetSystemMetrics,
    GetWindowRect, HWND_BOTTOM, LWA_COLORKEY, MSG, PostQuitMessage, RegisterClassW, SM_CXSCREEN,
    SM_CYSCREEN, SWP_NOACTIVATE, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    TranslateMessage, WM_DESTROY, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

const PLOW_INTERVAL_SEC: f32 = 120.0;
const PLOW_SPEED_PX_SEC: f32 = 375.0;

struct Flake {
    x: f32,
    y: f32,
    size: i32,
    speed_y: f32,
    speed_x: f32,
}

struct Plow {
    active: bool,
    x: f32,
    collected: f32,
    timer_sec: f32,
    anim_time: f32,
}

struct SnowState {
    width: i32,
    height: i32,
    ground_y: i32,
    flakes: Vec<Flake>,
    drift: Vec<f32>,
    plow: Plow,
    last_frame: Instant,
}

impl SnowState {
    fn new(width: i32, height: i32, ground_y: i32) -> Self {
        let mut rng = rand::rng();
        let mut flakes = Vec::with_capacity(300);

        for _ in 0..300 {
            flakes.push(Flake {
                x: rng.random_range(0.0..width as f32),
                y: rng.random_range(0.0..ground_y as f32),
                size: rng.random_range(2..=4),
                speed_y: rng.random_range(50.0..145.0),
                speed_x: rng.random_range(-22.0..22.0),
            });
        }

        let drift = vec![0.0; width.max(1) as usize];

        let plow = Plow {
            active: false,
            x: -110.0,
            collected: 0.0,
            timer_sec: 0.0,
            anim_time: 0.0,
        };

        Self {
            width,
            height,
            ground_y,
            flakes,
            drift,
            plow,
            last_frame: Instant::now(),
        }
    }

    fn update(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;

        let mut rng = rand::rng();
        let w = self.width as f32;
        let w_len = self.drift.len();

        // 1. Обновляем падающие снежинки
        for f in &mut self.flakes {
            f.y += f.speed_y * dt;
            f.x += f.speed_x * dt;

            if f.x < 0.0 {
                f.x += w;
            } else if f.x >= w {
                f.x -= w;
            }

            let ix = (f.x as usize).min(w_len - 1);
            let surface_y = self.ground_y as f32 - self.drift[ix];

            if f.y >= surface_y {
                // Неравномерное накопление снега
// Снег сразу образует заметные сугробы
let add = f.size as f32 * 0.22;
let radius: isize = 18;

for offset in -radius..=radius {
    let nx = ix as isize + offset;

    if nx >= 0 && (nx as usize) < w_len {
        let norm =
            (offset as f32 / radius as f32) * std::f32::consts::FRAC_PI_2;

        let weight = norm.cos().powi(2);

        self.drift[nx as usize] += add * weight;
    }
}
                f.y = -rng.random_range(100.0..500.0);
                f.x = rng.random_range(0.0..w);
            }
        }

        // 2. Логика снегоуборщика
        self.plow.anim_time += dt;

        if !self.plow.active {
            self.plow.timer_sec += dt;

            if self.plow.timer_sec >= PLOW_INTERVAL_SEC {
                self.plow.active = true;
                self.plow.x = -100.0;
                self.plow.collected = 0.0;
                self.plow.timer_sec = 0.0;
            }
        } else {
            let prev_x = self.plow.x;
            self.plow.x += PLOW_SPEED_PX_SEC * dt;

            let start_ix = (prev_x.max(0.0) as usize).min(w_len);
            let end_ix = (self.plow.x.max(0.0) as usize).min(w_len);

            for i in start_ix..end_ix {
                self.plow.collected += self.drift[i];
                self.drift[i] = 0.0;
            }

            // Формируем волну сдвигаемого снега
            if self.plow.collected > 0.0 && end_ix < w_len {
                let mound_width = 55usize;
                let peak = (self.plow.collected * 0.012).min(55.0);

                for offset in 0..mound_width {
                    let idx = end_ix + offset;

                    if idx < w_len {
                        let t = 1.0 - (offset as f32 / mound_width as f32);
                        let wave_h = peak * t.powf(1.5);

                        if wave_h > self.drift[idx] {
                            self.drift[idx] = wave_h;
                        }
                    }
                }
            }

            if self.plow.x > w + 120.0 {
                self.plow.active = false;
                self.plow.collected = 0.0;
            }
        }

        // 3. Сглаживание контура сугроба
        if w_len > 2 {
            let plow_cut = if self.plow.active {
                self.plow.x.max(0.0) as usize
            } else {
                0
            };

            for _ in 0..1 {
                let mut prev = self.drift[0];

                for i in 1..(w_len - 1) {
                    let curr = self.drift[i];
                    let next = self.drift[i + 1];

                    if !self.plow.active || i > plow_cut + 2 || i + 15 < plow_cut {
                        self.drift[i] = (prev + curr * 2.0 + next) * 0.25;
                    }

                    prev = curr;
                }
            }
        }
    }
}

thread_local! {
    static SNOW: RefCell<Option<SnowState>> = const { RefCell::new(None) };
}

fn get_taskbar_top(screen_height: i32) -> i32 {
    unsafe {
        if let Ok(taskbar) = FindWindowW(w!("Shell_TrayWnd"), None) {
            let mut rect = RECT::default();

            if GetWindowRect(taskbar, &mut rect).is_ok() && rect.top > 0 {
                return rect.top;
            }
        }

        screen_height - 48
    }
}

// Рисуем мультяшный снегоуборщик
unsafe fn draw_snowplow(
    mem_dc: windows::Win32::Graphics::Gdi::HDC,
    plow: &Plow,
    ground_y: i32,
) {
    unsafe {
        let bx = plow.x as i32;
        let bounce = ((plow.anim_time * 12.0) as i32) % 2;
        let base_y = ground_y - bounce;

        let shadow_brush = CreateSolidBrush(COLORREF(0x00403020));
        let old_brush = SelectObject(mem_dc, shadow_brush);
        let old_pen = SelectObject(mem_dc, GetStockObject(NULL_PEN));

        let _ = RoundRect(
            mem_dc,
            bx - 88,
            ground_y - 4,
            bx - 4,
            ground_y + 1,
            4,
            4,
        );

        let body_brush = CreateSolidBrush(COLORREF(0x001878FF));
        let dark_pen = CreatePen(PS_SOLID, 2, COLORREF(0x00152535));

        SelectObject(mem_dc, body_brush);
        SelectObject(mem_dc, dark_pen);

        let _ = RoundRect(
            mem_dc,
            bx - 82,
            base_y - 28,
            bx - 16,
            base_y - 8,
            8,
            8,
        );

        let cab_brush = CreateSolidBrush(COLORREF(0x00258EFF));
        SelectObject(mem_dc, cab_brush);

        let _ = RoundRect(
            mem_dc,
            bx - 68,
            base_y - 48,
            bx - 28,
            base_y - 24,
            8,
            8,
        );

        let glass_brush = CreateSolidBrush(COLORREF(0x00FFE8C0));
        SelectObject(mem_dc, glass_brush);

        let _ = RoundRect(
            mem_dc,
            bx - 52,
            base_y - 44,
            bx - 32,
            base_y - 28,
            5,
            5,
        );

        let beacon_color = if ((plow.anim_time * 5.0) as i32) % 2 == 0 {
            COLORREF(0x0000D8FF)
        } else {
            COLORREF(0x00205090)
        };

        let beacon_brush = CreateSolidBrush(beacon_color);
        SelectObject(mem_dc, beacon_brush);

        let _ = RoundRect(
            mem_dc,
            bx - 54,
            base_y - 54,
            bx - 42,
            base_y - 47,
            4,
            4,
        );

        let blade_brush = CreateSolidBrush(COLORREF(0x0020C0FF));
        SelectObject(mem_dc, blade_brush);

        let blade_pts = [
            POINT {
                x: bx - 16,
                y: base_y - 30,
            },
            POINT {
                x: bx - 4,
                y: base_y - 30,
            },
            POINT {
                x: bx + 2,
                y: base_y - 1,
            },
            POINT {
                x: bx - 18,
                y: base_y - 1,
            },
        ];

        let _ = Polygon(mem_dc, &blade_pts);

        let tire_brush = CreateSolidBrush(COLORREF(0x00282828));
        let rim_brush = CreateSolidBrush(COLORREF(0x00D0D0D0));

        SelectObject(mem_dc, tire_brush);
        let _ = Ellipse(mem_dc, bx - 78, ground_y - 22, bx - 54, ground_y + 1);

        SelectObject(mem_dc, rim_brush);
        let _ = Ellipse(mem_dc, bx - 71, ground_y - 15, bx - 61, ground_y - 5);

        SelectObject(mem_dc, tire_brush);
        let _ = Ellipse(mem_dc, bx - 42, ground_y - 18, bx - 22, ground_y + 1);

        SelectObject(mem_dc, rim_brush);
        let _ = Ellipse(mem_dc, bx - 36, ground_y - 12, bx - 28, ground_y - 4);

        SelectObject(mem_dc, old_pen);
        SelectObject(mem_dc, old_brush);

        let _ = DeleteObject(shadow_brush);
        let _ = DeleteObject(body_brush);
        let _ = DeleteObject(dark_pen);
        let _ = DeleteObject(cab_brush);
        let _ = DeleteObject(glass_brush);
        let _ = DeleteObject(beacon_brush);
        let _ = DeleteObject(blade_brush);
        let _ = DeleteObject(tire_brush);
        let _ = DeleteObject(rim_brush);
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class_name = w!("CartoonSnowplowClass");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };

        RegisterClassW(&wc);

        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        let ground_y = get_taskbar_top(height);

        SNOW.with(|s| {
            *s.borrow_mut() = Some(SnowState::new(width, height, ground_y))
        });

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("Desktop Snowplow"),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            width,
            height,
            None,
            None,
            instance,
            None,
        )?;

        SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, width, height, SWP_NOACTIVATE)?;

        SetLayeredWindowAttributes(
            hwnd,
            COLORREF(0x00010101),
            0,
            LWA_COLORKEY,
        )?;

        SetTimer(hwnd, 1, 7, None);

        let mut msg = MSG::default();

        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Ok(())
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => {
                if (GetAsyncKeyState(VK_F12.0 as i32) as u16 & 0x8000) != 0 {
                    PostQuitMessage(0);
                    return LRESULT(0);
                }

                SNOW.with(|s| {
                    if let Some(state) = s.borrow_mut().as_mut() {
                        state.update();
                    }
                });

                let _ = InvalidateRect(hwnd, None, false);

                LRESULT(0)
            }

            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                SNOW.with(|s| {
                    if let Some(state) = &*s.borrow() {
                        let mem_dc = CreateCompatibleDC(hdc);
                        let mem_bmp =
                            CreateCompatibleBitmap(hdc, state.width, state.height);

                        let old_bmp = SelectObject(mem_dc, mem_bmp);

                        let bg_brush = CreateSolidBrush(COLORREF(0x00010101));

                        let rect = RECT {
                            left: 0,
                            top: 0,
                            right: state.width,
                            bottom: state.height,
                        };

                        FillRect(mem_dc, &rect, bg_brush);
                        let _ = DeleteObject(bg_brush);

                        let white_brush = GetStockObject(WHITE_BRUSH);
                        let old_brush = SelectObject(mem_dc, white_brush);
                        let old_pen = SelectObject(mem_dc, GetStockObject(NULL_PEN));

                        // 1. Падающие снежинки
                        for f in &state.flakes {
                            let x = f.x as i32;
                            let y = f.y as i32;

                            let _ = Ellipse(
                                mem_dc,
                                x - f.size,
                                y - f.size,
                                x + f.size,
                                y + f.size,
                            );
                        }

                        // 2. Неравномерный сугроб
                        if state.drift.iter().any(|&h| h > 0.3) {
                            let step = 4usize;

                            let mut points =
                                Vec::with_capacity(state.width as usize / step + 4);

                            points.push(POINT {
                                x: 0,
                                y: state.ground_y,
                            });

                            let mut x = 0usize;

                            while x < state.drift.len() {
                                points.push(POINT {
                                    x: x as i32,
                                    y: state.ground_y
                                        - state.drift[x].round() as i32,
                                });

                                x += step;
                            }

                            if let Some(&last_h) = state.drift.last() {
                                points.push(POINT {
                                    x: state.width,
                                    y: state.ground_y - last_h.round() as i32,
                                });
                            }

                            points.push(POINT {
                                x: state.width,
                                y: state.ground_y,
                            });

                            let mut shadow_points = points.clone();

                            for (idx, p) in shadow_points[1..points.len() - 1]
                                .iter_mut()
                                .enumerate()
                            {
                                let sample_x =
                                    (idx * step).min(state.drift.len() - 1);

                                let h = state.drift[sample_x];

                                if h > 1.5 {
                                    p.y -= ((h - 1.5) * 0.25)
                                        .min(4.0)
                                        .round() as i32;
                                }
                            }

                            let shadow_brush =
                                CreateSolidBrush(COLORREF(0x00F5DEC4));

                            let shadow_pen =
                                CreatePen(PS_SOLID, 2, COLORREF(0x00E8C8A0));

                            SelectObject(mem_dc, shadow_brush);
                            SelectObject(mem_dc, shadow_pen);

                            let _ = Polygon(mem_dc, &shadow_points);

                            let snow_brush =
                                CreateSolidBrush(COLORREF(0x00FFFFFF));

                            let snow_pen =
                                CreatePen(PS_SOLID, 2, COLORREF(0x00FFF8F0));

                            SelectObject(mem_dc, snow_brush);
                            SelectObject(mem_dc, snow_pen);

                            let _ = Polygon(mem_dc, &points);

                            let _ = DeleteObject(shadow_brush);
                            let _ = DeleteObject(shadow_pen);
                            let _ = DeleteObject(snow_brush);
                            let _ = DeleteObject(snow_pen);
                        }

                        // 3. Рисуем снегоуборщик
                        if state.plow.active {
                            draw_snowplow(
                                mem_dc,
                                &state.plow,
                                state.ground_y,
                            );
                        }

                        let _ = BitBlt(
                            hdc,
                            0,
                            0,
                            state.width,
                            state.height,
                            mem_dc,
                            0,
                            0,
                            SRCCOPY,
                        );

                        SelectObject(mem_dc, old_pen);
                        SelectObject(mem_dc, old_brush);
                        SelectObject(mem_dc, old_bmp);

                        let _ = DeleteObject(mem_bmp);
                        let _ = DeleteDC(mem_dc);
                    }
                });

                let _ = EndPaint(hwnd, &ps);

                LRESULT(0)
            }

            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }

            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}