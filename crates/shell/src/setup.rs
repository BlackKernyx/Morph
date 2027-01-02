//! Morph Setup. No application shell or welcome tour runs in this process.
use crate::install::{self, Plan};
use smooth_compose::{Align, Gfx, Layer, Painter, TextStyle};
use smooth_core::edit::{Move, TextBox};
use smooth_core::{
    color::{rgb, Color},
    rect, Rect,
};
use smooth_platform::{clipboard, util};
use std::{path::PathBuf, sync::mpsc};
use windows::{
    core::{w, Interface, Result},
    Win32::{
        Foundation::*,
        System::{
            Com::*,
            LibraryLoader::GetModuleHandleW,
            WinRT::{Composition::ICompositorDesktopInterop, *},
        },
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
const W: f32 = 742.;
const H: f32 = 468.;
const STEPS: [&str; 5] = ["Расположение", "Пользователи", "Ярлыки", "Установка", "Завершение"];
const WHITE: u32 = 0xf8f5f3;
const DIM: u32 = 0xc9c3c4;
const CORAL: u32 = 0xffb8a0;
pub fn mark(p: &Painter, r: Rect, accent: Color) {
    for (i, h) in [0.6, 0.92, 0.54, 0.92, 0.6].into_iter().enumerate() {
        p.fill(rect(r.x + i as f32 * r.w * 0.205, r.cy() - r.h * h / 2., r.w * 0.16, r.h * h), r.w * 0.08, accent.mix(rgb(WHITE), i as f32 * 0.08));
    }
}
fn text(p: &Painter, s: &str, r: Rect, size: f32, weight: u16, c: u32) {
    p.text(s, r, TextStyle { size, weight, align: Align::Left, wrap: true, color: rgb(c) })
}
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Close,
    Back,
    Next,
    Path,
    Input,
    Change,
    ScopeInfo,
    Mine,
    All,
    Desktop,
    Start,
    Launch,
}
pub enum Phase {
    Progress(u8),
    Done(std::result::Result<Option<install::Previous>, String>),
}
struct Wizard {
    plan: Plan,
    page: usize,
    path: TextBox,
    first: usize,
    high: Option<u16>,
    changing: bool,
    scope_info: bool,
    launch: bool,
    scale: f32,
    spots: Vec<(Rect, Button)>,
    hot: Option<Button>,
    down: Option<Button>,
    focus: Option<Button>,
    error: String,
    stage: u8,
    rx: Option<mpsc::Receiver<Phase>>,
}
const FIELD: Rect = rect(247., 182., 340., 48.);
impl Wizard {
    fn editing(&self) -> bool {
        self.page == 0 && !self.plan.shared && (self.changing || !self.plan.update)
    }
    fn changed(&mut self) {
        self.error.clear();
        self.plan.choose(&self.path.text);
    }
    unsafe fn key(&mut self, h: HWND, key: usize) -> bool {
        let ctrl = GetKeyState(17) < 0;
        let shift = GetKeyState(16) < 0;
        match VIRTUAL_KEY(key as u16) {
            VK_LEFT => self.path.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => self.path.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => self.path.go(Move::Start, shift),
            VK_END => self.path.go(Move::End, shift),
            VK_BACK => self.path.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => self.path.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_A if ctrl => self.path.select_all(),
            VK_C | VK_X if ctrl => {
                let selected = self.path.selected();
                if !selected.is_empty() {
                    clipboard::write(util::id(h), &clipboard::Clip::Text(selected));
                    if key == VK_X.0 as usize {
                        self.path.insert("")
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(clipboard::Clip::Text(s)) = clipboard::read(util::id(h)) {
                    self.path.insert(&s)
                }
            }
            _ => return false,
        }
        self.changed();
        true
    }
    fn character(&mut self, value: u16) {
        if (0xd800..=0xdbff).contains(&value) {
            self.high = Some(value);
            return;
        }
        let c = if let Some(hi) = self.high.take() { char::decode_utf16([hi, value]).next().and_then(|u| u.ok()) } else { char::from_u32(value.into()) };
        if let Some(c) = c.filter(|v| !v.is_control()) {
            self.path.insert(&c.to_string());
            self.changed();
        }
    }

    fn hit(&self, l: LPARAM) -> Option<Button> {
        self.spots.iter().find(|(r, _)| r.contains(l.0 as i16 as f32 / self.scale, (l.0 >> 16) as i16 as f32 / self.scale)).map(|v| v.1)
    }
    fn paint(&mut self, layer: &Layer) -> Result<()> {
        let mut spots = vec![];
        let page = self.page;
        let plan = &self.plan;
        let busy = self.rx.is_some();
        let home = plan.location();
        let editing = self.editing();
        let mut first = 0;
        layer.paint(W, H, self.scale, |p| {
            p.fill_gradient(rect(0., 0., W, H), 24., &[(0., rgb(0x292629)), (0.52, rgb(0x1c1b1e)), (1., rgb(0x222123))], true);
            p.stroke(rect(1., 1., W - 2., H - 2.), 23., 1., rgb(WHITE).alpha(0.26));
            p.fill_gradient(rect(12., 12., 205., H - 24.), 18., &[(0., rgb(0x413436)), (0.6, rgb(0x312e31)), (1., rgb(0x2c2a2d))], false);
            mark(p, rect(32., 34., 35., 34.), rgb(CORAL));
            text(p, "Morph", rect(79., 30., 117., 40.), 24., 650, WHITE);
            text(p, env!("CARGO_PKG_VERSION"), rect(80., 63., 120., 20.), 12., 480, DIM);
            for (i, label) in STEPS.iter().enumerate() {
                let y = 117. + i as f32 * 53.;
                if page == i {
                    p.fill(rect(22., y - 3., 185., 43.), 13., rgb(CORAL).alpha(0.14))
                }
                let c = if page >= i { CORAL } else { DIM };
                let badge = rect(32., y + 5., 27., 27.);
                p.fill(badge, 14., rgb(c).alpha(0.12));
                if i < page {
                    p.icon('\u{E73E}', badge, 13., rgb(CORAL))
                } else {
                    text(p, &(i + 1).to_string(), rect(41., y + 5., 18., 27.), 14., 600, c)
                }
                text(p, label, rect(71., y, 133., 37.), 14., 580, c)
            }
            text(p, "Windows 11   /   x64", rect(35., 388., 171., 22.), 13., 520, WHITE);
            text(p, "Smooth  ·  GPL-3.0-only", rect(35., 412., 174., 21.), 12., 440, DIM);
            let mut button = |id: Button, r: Rect, name: &str, sub: &str, on: bool| {
                let primary = id == Button::Next;
                let hover = self.hot == Some(id) || self.focus == Some(id);
                let r = if self.down == Some(id) { r.inset(1., 1.) } else { r };
                let active = rgb(CORAL);
                p.fill(
                    r,
                    13.,
                    if primary {
                        active.mix(rgb(WHITE), if hover { 0.24 } else { 0. })
                    } else if on {
                        active.alpha(0.14)
                    } else {
                        rgb(WHITE).alpha(if hover { 0.13 } else { 0.064 })
                    },
                );
                if self.focus == Some(id) || on {
                    p.stroke(r, 13., 1.2, if self.focus == Some(id) { rgb(WHITE) } else { active.alpha(0.65) })
                }
                if sub.is_empty() {
                    p.text(name, r.inset(5., 1.), TextStyle { color: rgb(if primary { 0x331b16 } else { WHITE }), size: 15., weight: 620, align: Align::Center, wrap: false })
                } else {
                    let badge = rect(r.x + 17., r.cy() - 11., 22., 22.);
                    let radio = matches!(id, Button::Mine | Button::All);
                    let radius = if radio { 11. } else { 6. };
                    p.stroke(badge, radius, 1.5, if on { active } else { rgb(DIM) });
                    if on {
                        if radio {
                            p.fill(badge.inset(5., 5.), 6., active)
                        } else {
                            p.icon('\u{E73E}', badge, 14., active)
                        }
                    }
                    text(p, name, rect(r.x + 54., r.y + 8., r.w - 62., 26.), 15., 620, WHITE);
                    text(p, sub, rect(r.x + 54., r.y + 34., r.w - 64., r.h - 41.), 13., 450, DIM)
                }
                spots.push((r, id));
            };
            let heading = match page {
                0 if plan.update && self.changing => "Перенести Morph",
                0 if plan.update => "Где обновить Morph?",
                0 => "Куда установить Morph?",
                1 => "Кто будет пользоваться?",
                2 => "Где создать ярлыки?",
                3 if busy => "Устанавливаем Morph",
                3 if plan.moving() => "Перенос и обновление",
                3 if plan.update => "Обновление Morph",
                3 => "Всё готово к установке",
                _ => "Morph установлен",
            };
            text(p, heading, rect(247., 42., 454., 49.), 26., 640, WHITE);
            let row = |y| rect(247., y, 463., 74.);
            let desc = |s: &str| text(p, s, rect(247., 94., 459., 61.), 15., 425, DIM);
            match page {
                0 if editing => {
                    desc(if plan.update {
                        "Мастер добавит подпапку Morph. Пространства, виджеты и настройки останутся в вашем профиле."
                    } else {
                        "Введите путь или выберите папку. Мастер добавит подпапку Morph, если её нет в конце пути."
                    });
                    text(p,"Папка программы",rect(248.,151.,269.,25.),14.,600,WHITE);
                    let focused=self.focus==Some(Button::Input);
                    p.fill(FIELD,11.,rgb(0x151416));
                    p.stroke(FIELD,11.,1.2,rgb(if focused {CORAL} else {DIM}).alpha(if focused {0.95}else{0.44}));
                    let area=FIELD.inset(12.,2.);
                    let f=&self.path;
                    let width=|s:&str|p.measure(s,14.,480);
                    let before=f.before(f.caret);
                    if width(&before)>area.w-3. {
                        let mut end=f.caret;
                        while first<end {
                            let mid=(first+end)/2;
                            if width(&before.chars().skip(mid).collect::<String>())>area.w-3. {first=mid+1}else{end=mid}
                        }
                    }
                    let x=|n:usize| area.x + width(&f.before(n).chars().skip(first).collect::<String>()).min(area.w);
                    if focused {
                        let (a,b)=f.selection();
                        if a!=b {
                            p.fill(rect(x(a),area.y+9.,x(b)-x(a),area.h-18.),3.,rgb(CORAL).alpha(0.26));
                        }
                        p.fill(rect(x(f.caret),area.y+10.,1.4,area.h-20.),0.,rgb(CORAL));
                    }
                    p.text(&f.text.chars().skip(first).collect::<String>(),area,TextStyle{size:14.,weight:480,color:rgb(WHITE),align:Align::Left,wrap:false});
                    button(Button::Path,rect(596.,182.,114.,48.),"Обзор…","",false);
                    let summary=if home.as_os_str().is_empty(){"Введите путь к папке".into()}else{format!("Итоговая папка  ·  {}",home.display())};
                    text(p,&summary,rect(248.,234.,460.,48.),13.,450,DIM);
                    if plan.update {
                        button(Button::Change,rect(247.,285.,224.,36.),"Оставить текущую папку","",false);
                    }
                }
                0 => {
                    desc(if plan.shared {
                        "Общая копия всегда находится в Program Files. Пользовательские настройки хранятся отдельно."
                    } else {
                        "Мастер сохранит текущую папку. Чтобы выбрать другую, нажмите «Перенести Morph»."
                    });
                    let r=rect(247.,167.,462.,90.);
                    p.fill(r,16.,rgb(WHITE).alpha(0.065));
                    p.icon('\u{E8B7}',rect(262.,195.,37.,35.),23.,rgb(CORAL));
                    text(p,&home.to_string_lossy(),rect(312.,172.,383.,80.),14.,530,WHITE);
                    if !plan.shared {
                        button(Button::Change,rect(247.,273.,201.,44.),"Перенести Morph","",false);
                    }
                }
                1 if plan.update => {
                    desc("Обновление сохраняет доступ к программе. Изменение папки не меняет круг пользователей.");
                    let r=row(155.);
                    p.fill(r,14.,rgb(CORAL).alpha(0.10));
                    p.icon('\u{E72E}',rect(259.,176.,30.,31.),18.,rgb(CORAL));
                    text(p,if plan.shared {"Для всех пользователей"}else{"Только для меня"},rect(301.,164.,394.,27.),16.,580,WHITE);
                    text(p,"Текущая область установки",rect(301.,190.,394.,25.),13.,440,DIM);
                    button(Button::ScopeInfo,rect(247.,240.,242.,40.),if self.scope_info {"Скрыть пояснение"}else{"Как изменить доступ?"},"",self.scope_info);
                    if self.scope_info {
                        text(p,"Для смены доступа отдельно удалите Morph через «Установленные приложения», оставив данные профиля. Затем запустите мастер заново. Общая установка требует прав администратора.",rect(247.,287.,464.,95.),14.,450,DIM);
                    }
                }
                1 => {
                    desc("Общая установка использует Program Files и требует прав администратора. У каждого пользователя свой профиль.");
                    button(Button::Mine, row(164.), "Только для меня", "Использовать папку, выбранную на первом шаге.", !plan.shared);
                    button(Button::All, row(250.), "Для всех пользователей", "Установить в Program Files\\Morph.", plan.shared);
                }
                2 => {
                    desc("Выберите нужные ярлыки. Автозапуск настраивается отдельно в Morph.");
                    button(Button::Desktop, row(164.), "На рабочем столе", "Создать ярлык Morph рядом с другими приложениями.", plan.desktop);
                    button(Button::Start, row(250.), "В меню «Пуск»", "Показывать Morph в списке приложений.", plan.start);
                }
                3 if busy => {
                    let titles = ["Подготовка", "Проверяем файлы", "Завершаем предыдущий сеанс", "Сохраняем программу", "Регистрируем установку"];
                    desc(titles[self.stage.min(4) as usize]);
                    p.fill(rect(247., 193., 456., 9.), 5., rgb(WHITE).alpha(0.16));
                    p.fill(rect(247., 193., self.stage as f32 * 91., 9.), 5., rgb(CORAL));
                    text(p, "При обновлении временно появится панель Windows.", rect(247., 221., 459., 60.), 14., 480, DIM);
                }
                3 => {
                    desc(&home.to_string_lossy());
                    let rows = [
                        ("Доступ", if plan.shared { "Все пользователи" } else { "Только для меня" }),
                        (
                            "Ярлыки",
                            match (plan.desktop, plan.start) {
                                (true, true) => "Рабочий стол и «Пуск»",
                                (true, false) => "Рабочий стол",
                                (false, true) => "Меню «Пуск»",
                                _ => "Без ярлыков",
                            },
                        ),
                    ];
                    for (i, (a, b)) in rows.iter().enumerate() {
                        let y = 161. + i as f32 * 38.;
                        text(p, a, rect(247., y, 130., 35.), 14., 460, DIM);
                        text(p, b, rect(387., y, 320., 35.), 15., 610, WHITE)
                    }
                    text(p, if plan.moving() {"Без цифровой подписи. На время переноса появится панель Windows. После запуска предыдущая версия останется в папке rollback по старому адресу."} else {"Тестовая сборка без цифровой подписи. При обновлении временно вернётся рабочий стол Windows. Настройки сохранятся."}, rect(247., 239., 462., 79.), 14., 490, 0xffd9aa);
                }
                _ => {
                    desc(if plan.update {
                        if plan.shared {
                            "Версия обновлена. Для отката используйте копию в папке rollback."
                        } else {
                            "Оставьте запуск включённым для автоматического отката при ошибке старта."
                        }
                    } else {
                        "При первом запуске вы сможете выбрать рабочий стол и панель задач независимо."
                    });
                    button(Button::Launch, row(180.), "Запустить Morph", "Открыть приложение после завершения установки.", self.launch);
                }
            }
            if !self.error.is_empty() {
                text(p, &self.error, rect(246., 325., 464., 59.), 13., 510, 0xffb5ac)
            }
            if !busy {
                if page < 4 {
                    button(Button::Close, rect(684., 16., 36., 32.), "×", "", false);
                }
                if page > 0 && page < 4 {
                    button(Button::Back, rect(248., 391., 108., 45.), "Назад", "", false)
                }
                button(
                    Button::Next,
                    rect(541., 391., 169., 45.),
                    match page {
                        3 if plan.moving() => "Перенести",
                        3 if plan.update => "Обновить",
                        3 => "Установить",
                        4 => "Готово",
                        _ => "Далее  →",
                    },
                    "",
                    false,
                );
            }
        })?;
        if editing {
            spots.insert(0, (FIELD, Button::Input))
        }
        self.first = first;
        self.spots = spots;
        Ok(())
    }
    fn action(&mut self, h: HWND, id: Button) -> bool {
        if self.rx.is_some() {
            return false;
        }
        self.focus = None;
        self.error.clear();
        match id {
            Button::Close => {
                self.launch = false;
                return true;
            }
            Button::Back => self.page = self.page.saturating_sub(1),
            Button::Next if self.page == 4 => return true,
            Button::Next if self.page == 3 => {
                let plan = self.plan.clone();
                let (tx, rx) = mpsc::channel();
                self.stage = 0;
                let window = util::id(h);
                let worker = std::thread::Builder::new().name("morph-install".into()).spawn(move || {
                    let notify = |v| {
                        let _ = tx.send(v);
                        unsafe {
                            let _ = PostMessageW(Some(util::hwnd(window)), WM_APP + 5, WPARAM(0), LPARAM(0));
                        }
                    };
                    let result = install::apply(&plan, |i| notify(Phase::Progress(i)));
                    notify(Phase::Done(result.map_err(|e| e.message().to_string())));
                });
                if worker.is_ok() {
                    self.rx = Some(rx)
                } else {
                    self.error = "Не удалось запустить установку".into()
                }
            }
            Button::Next if self.page == 0 => {
                if self.changing && !self.plan.moving() {
                    self.focus = Some(Button::Input);
                    self.error = "Выберите другую папку или нажмите «Оставить текущую папку».".into();
                } else if let Err(e) = self.plan.validate() {
                    if self.editing() {
                        self.focus = Some(Button::Input);
                    }
                    self.error = e.message().to_string();
                } else {
                    self.page += 1;
                }
            }
            Button::Next => self.page += 1,
            Button::Input => self.focus = Some(Button::Input),
            Button::Change => {
                self.changing = !self.changing;
                if let Some(old) = self.plan.existing.clone() {
                    self.path.set(&old.to_string_lossy());
                    self.plan.dir = old;
                }
                if self.changing {
                    self.focus = Some(Button::Input);
                    self.path.select_all();
                }
            }
            Button::Path => {
                if let Some(dir) = pick(h) {
                    self.plan.choose(&dir.to_string_lossy());
                    self.path.set(&self.plan.dir.to_string_lossy());
                }
                self.focus = Some(Button::Input);
            }
            Button::ScopeInfo => self.scope_info ^= true,
            Button::Mine | Button::All => self.plan.shared = id == Button::All,
            Button::Desktop => self.plan.desktop ^= true,
            Button::Start => self.plan.start ^= true,
            Button::Launch => self.launch ^= true,
        }
        false
    }
}
fn pick(h: HWND) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetTitle(w!("Выберите папку для Morph")).ok()?;
        dialog.SetOkButtonLabel(w!("Выбрать папку")).ok()?;
        dialog.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT | FOS_NOCHANGEDIR).ok()?;
        dialog.Show(Some(h)).ok()?;
        dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(util::take).map(PathBuf::from)
    }
}
unsafe extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CLOSE => {
            let _ = PostMessageW(Some(h), WM_APP + 6, w, l);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub fn run(plan: Plan) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let gfx = Gfx::new()?;
        let instance = GetModuleHandleW(None)?.into();
        let class = w!("MorphSetupWindow");
        RegisterClassW(&WNDCLASSW { hInstance: instance, lpszClassName: class, lpfnWndProc: Some(window), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))?;
        let (sx, sy) = ((work.right - work.left) as f32, (work.bottom - work.top) as f32);
        let scale = (windows::Win32::UI::HiDpi::GetDpiForSystem() as f32 / 96.).min((sx - 16.) / W).min((sy - 16.) / H);
        let (width, height) = ((W * scale).ceil() as i32, (H * scale).ceil() as i32);
        let h = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            class,
            w!("Morph Setup"),
            WS_POPUP | WS_SYSMENU,
            work.left + (sx as i32 - width) / 2,
            work.top + (sy as i32 - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let target = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
        let layer = gfx.layer()?;
        target.SetRoot(&layer.visual)?;
        let path = TextBox::new(&plan.dir.to_string_lossy());
        let mut a = Wizard {
            plan,
            page: 0,
            path,
            first: 0,
            high: None,
            changing: false,
            scope_info: false,
            launch: true,
            scale,
            spots: vec![],
            hot: None,
            down: None,
            focus: None,
            error: String::new(),
            stage: 0,
            rx: None,
        };
        a.paint(&layer)?;
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let mut previous = None;
        loop {
            let mut msg = MSG::default();
            if GetMessageW(&mut msg, None, 0, 0).0 <= 0 {
                return Ok(());
            }
            if msg.hwnd != h {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
            let hit = a.hit(msg.lParam);
            let action = match msg.message {
                WM_MOUSEMOVE => {
                    if hit == a.hot {
                        continue;
                    }
                    a.hot = hit;
                    None
                }
                WM_LBUTTONDOWN => {
                    if hit.is_none() && ((msg.lParam.0 >> 16) as f32) < scale * 41. {
                        let _ = ReleaseCapture();
                        SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(msg.lParam));
                        continue;
                    }
                    SetCapture(h);
                    a.down = hit;
                    None
                }
                WM_LBUTTONUP => {
                    let _ = ReleaseCapture();
                    if hit == Some(Button::Input) && a.down == hit {
                        let x = msg.lParam.0 as i16 as f32 / a.scale - FIELD.x - 12.;
                        let at = gfx.shared.char_at(&a.path.text.chars().skip(a.first).collect::<String>(), 14., 480, x.max(0.));
                        a.path.place(a.first + at, GetKeyState(16) < 0);
                    }
                    a.down.take().filter(|v| Some(*v) == hit)
                }
                WM_CHAR if a.focus == Some(Button::Input) && a.editing() => {
                    a.character(msg.wParam.0 as u16);
                    None
                }
                WM_KEYDOWN if a.focus == Some(Button::Input) && a.editing() && !matches!(msg.wParam.0, 9 | 13 | 27) => {
                    if !a.key(h, msg.wParam.0) {
                        let _ = TranslateMessage(&msg);
                        continue;
                    }
                    None
                }
                WM_KEYDOWN if a.rx.is_none() => match msg.wParam.0 {
                    27 if a.changing && a.page == 0 => Some(Button::Change),
                    13 if a.focus == Some(Button::Input) => Some(Button::Next),
                    27 => Some(Button::Close),
                    13 | 32 => Some(a.focus.unwrap_or(Button::Next)),
                    9 => {
                        let n = a.spots.len();
                        let backwards = GetKeyState(16) < 0;
                        let index = a.spots.iter().position(|v| Some(v.1) == a.focus).map_or(if backwards { n - 1 } else { 0 }, |i| if backwards { (i + n - 1) % n } else { (i + 1) % n });
                        a.focus = Some(a.spots[index].1);
                        None
                    }
                    _ => continue,
                },
                v if v == WM_APP + 6 => Some(Button::Close),
                v if v == WM_APP + 5 => {
                    if let Some(rx) = a.rx.as_ref() {
                        match rx.try_recv() {
                            Ok(Phase::Progress(i)) => a.stage = i,
                            Ok(Phase::Done(r)) => {
                                a.rx = None;
                                match r {
                                    Ok(backup) => {
                                        previous = backup;
                                        a.page = 4
                                    }
                                    Err(e) => a.error = e,
                                }
                            }
                            _ => {}
                        }
                    }
                    None
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
            };
            if action.is_some_and(|id| a.action(h, id)) {
                break;
            }
            a.paint(&layer)?;
        }
        let _ = DestroyWindow(h);
        if a.page == 4 && a.launch {
            install::launch(&a.plan, previous)?;
        } else if a.page == 4 {
            if let Some(old) = previous {
                old.finish(&a.plan)?;
            }
        }
        Ok(())
    }
}
