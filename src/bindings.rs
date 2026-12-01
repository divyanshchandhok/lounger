//! Runtime bindings: turn profile commands into live actions and drive them
//! from controller state every tick.

use crate::keyboard::VirtualKeyboard;
use crate::keys::Key;
use crate::model::{Buttons, Input, InputKind, Mods, PadState, Vec2};
use crate::output::{MouseButton, Output, WHEEL_NOTCH};
use crate::profile::{Binding, tokenize};

/// Side effects that the engine handles outside the binding itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    ShowKeyboard,
    HideKeyboard,
    CycleKeyboardPage,
    ToggleHelp,
    TurnOffController,
    Launch { program: String, args: Vec<String> },
}

#[derive(Clone, Copy, Debug)]
pub struct MouseConfig {
    /// Pixels per second at full deflection.
    pub speed: f32,
    /// Pixels per second² added while the stick is pushed past the threshold.
    pub acceleration: f32,
    pub acceleration_threshold: f32,
    /// Wheel units (1/120 notch) per second at full deflection.
    pub wheel_speed: f32,
}

impl Default for MouseConfig {
    fn default() -> Self {
        Self { speed: 600.0, acceleration: 1500.0, acceleration_threshold: 0.95, wheel_speed: 4800.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BuildConfig {
    pub mouse: MouseConfig,
    pub repeat_delay: f64,
    pub repeat_interval: f64,
    pub trigger_threshold: f32,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self { mouse: MouseConfig::default(), repeat_delay: 0.5, repeat_interval: 1.0 / 30.0, trigger_threshold: 0.2 }
    }
}

/// Everything a binding may touch during a tick.
pub struct Ctx<'a> {
    pub out: &'a mut dyn Output,
    pub now: f64,
    pub dt: f64,
    pub next_mods: &'a mut Mods,
    pub mouse_scale: &'a mut f32,
    pub keyboard: &'a mut VirtualKeyboard,
    pub events: &'a mut Vec<Event>,
}

pub trait ButtonBinding: Send {
    fn pressed(&mut self, c: &mut Ctx);
    fn held(&mut self, _c: &mut Ctx) {}
    fn released(&mut self, _c: &mut Ctx) {}
}

pub trait StickBinding: Send {
    fn update(&mut self, axes: Vec2, c: &mut Ctx);
}

pub trait TriggerBinding: Send {
    fn update(&mut self, value: f32, c: &mut Ctx);
}

// ---------------------------------------------------------------------------
// Button actions

struct Nop;
impl ButtonBinding for Nop {
    fn pressed(&mut self, _: &mut Ctx) {}
}
impl StickBinding for Nop {
    fn update(&mut self, _: Vec2, _: &mut Ctx) {}
}
impl TriggerBinding for Nop {
    fn update(&mut self, _: f32, _: &mut Ctx) {}
}

/// Hold one key, or a `+` separated chord, for as long as the button is held.
struct KeyHold {
    keys: Vec<Key>,
}
impl ButtonBinding for KeyHold {
    fn pressed(&mut self, c: &mut Ctx) {
        for k in &self.keys {
            c.out.key(*k, true);
        }
    }
    fn released(&mut self, c: &mut Ctx) {
        for k in self.keys.iter().rev() {
            c.out.key(*k, false);
        }
    }
}

/// Tap a chord once (press all, release in reverse).
struct KeyCombo {
    keys: Vec<Key>,
}
impl ButtonBinding for KeyCombo {
    fn pressed(&mut self, c: &mut Ctx) {
        for k in &self.keys {
            c.out.key(*k, true);
        }
        for k in self.keys.iter().rev() {
            c.out.key(*k, false);
        }
    }
}

/// Auto-repeat: after `delay`, re-trigger the inner binding every `interval`.
struct Repeating {
    inner: Box<dyn ButtonBinding>,
    delay: f64,
    interval: f64,
    down_at: f64,
    last_repeat: f64,
    down: bool,
}
impl Repeating {
    fn new(inner: Box<dyn ButtonBinding>, cfg: &BuildConfig) -> Self {
        Self { inner, delay: cfg.repeat_delay, interval: cfg.repeat_interval.max(0.005), down_at: 0.0, last_repeat: 0.0, down: false }
    }
}
impl ButtonBinding for Repeating {
    fn pressed(&mut self, c: &mut Ctx) {
        self.down = true;
        self.inner.pressed(c);
        self.down_at = c.now;
        self.last_repeat = self.down_at + self.delay - self.interval;
    }
    fn held(&mut self, c: &mut Ctx) {
        self.inner.held(c);
        let mut guard = 0;
        while self.down && c.now - self.down_at >= self.delay && c.now - self.last_repeat >= self.interval && guard < 8 {
            self.last_repeat += self.interval;
            self.inner.released(c);
            self.inner.pressed(c);
            guard += 1;
        }
        if guard == 8 {
            // Catch up after a stall instead of machine-gunning keys.
            self.last_repeat = c.now;
        }
    }
    fn released(&mut self, c: &mut Ctx) {
        self.down = false;
        self.inner.released(c);
    }
}

struct MouseClick(MouseButton);
impl ButtonBinding for MouseClick {
    fn pressed(&mut self, c: &mut Ctx) {
        c.out.button(self.0, true);
    }
    fn released(&mut self, c: &mut Ctx) {
        c.out.button(self.0, false);
    }
}

struct ScrollStep(i32);
impl ButtonBinding for ScrollStep {
    fn pressed(&mut self, c: &mut Ctx) {
        c.out.scroll(self.0);
    }
}

struct TypeText(String);
impl ButtonBinding for TypeText {
    fn pressed(&mut self, c: &mut Ctx) {
        for ch in self.0.chars() {
            c.out.type_char(ch);
        }
    }
}

/// Holding the button activates a binding layer on the next tick.
struct Modifier(Mods);
impl ButtonBinding for Modifier {
    fn pressed(&mut self, c: &mut Ctx) {
        *c.next_mods |= self.0;
    }
    fn held(&mut self, c: &mut Ctx) {
        *c.next_mods |= self.0;
    }
}

struct Emit(Event);
impl ButtonBinding for Emit {
    fn pressed(&mut self, c: &mut Ctx) {
        c.events.push(self.0.clone());
    }
}

/// Types whatever key is currently highlighted on the on-screen keyboard,
/// with auto-repeat while held.
struct KeyboardSelect {
    cfg: BuildConfig,
    active: Option<Repeating>,
}
impl ButtonBinding for KeyboardSelect {
    fn pressed(&mut self, c: &mut Ctx) {
        if let Some(ch) = c.keyboard.selected_char() {
            let mut r = Repeating::new(Box::new(TypeText(ch.to_string())), &self.cfg);
            r.pressed(c);
            self.active = Some(r);
        }
    }
    fn held(&mut self, c: &mut Ctx) {
        if let Some(r) = &mut self.active {
            r.held(c);
        }
    }
    fn released(&mut self, c: &mut Ctx) {
        if let Some(mut r) = self.active.take() {
            r.released(c);
        }
    }
}

#[derive(Clone, Copy)]
enum KbModifier {
    Shift,
    Symbols,
}
struct KeyboardModifier(KbModifier);
impl ButtonBinding for KeyboardModifier {
    fn pressed(&mut self, c: &mut Ctx) {
        match self.0 {
            KbModifier::Shift => c.keyboard.shift = true,
            KbModifier::Symbols => c.keyboard.symbols = true,
        }
    }
    fn released(&mut self, c: &mut Ctx) {
        match self.0 {
            KbModifier::Shift => c.keyboard.shift = false,
            KbModifier::Symbols => c.keyboard.symbols = false,
        }
    }
}

/// Lets a trigger-style binding (e.g. the mouse scaler) sit on a button.
struct ButtonAsTrigger(Box<dyn TriggerBinding>);
impl ButtonBinding for ButtonAsTrigger {
    fn pressed(&mut self, c: &mut Ctx) {
        self.0.update(1.0, c);
    }
    fn held(&mut self, c: &mut Ctx) {
        self.0.update(1.0, c);
    }
    fn released(&mut self, c: &mut Ctx) {
        self.0.update(0.0, c);
    }
}

// ---------------------------------------------------------------------------
// Stick actions

struct MouseMove {
    cfg: MouseConfig,
    y_sign: f32,
    accel: f32,
    leftover: (f32, f32),
}
impl StickBinding for MouseMove {
    fn update(&mut self, axes: Vec2, c: &mut Ctx) {
        if axes.is_zero() {
            self.accel = 0.0;
            return;
        }
        let step = c.dt as f32 * *c.mouse_scale;
        if axes.length() > self.cfg.acceleration_threshold {
            self.accel += self.cfg.acceleration * step;
        } else {
            self.accel = (self.accel - self.cfg.acceleration * 2.0 * step).max(0.0);
        }
        let speed = (self.cfg.speed + self.accel) * step;
        let x = axes.x * speed + self.leftover.0;
        let y = axes.y * speed + self.leftover.1;
        let (ix, iy) = (x.trunc(), y.trunc());
        self.leftover = (x - ix, y - iy);
        c.out.move_relative(ix as i32, (iy * self.y_sign) as i32);
    }
}

struct MouseScroll {
    wheel_speed: f32,
    leftover: f32,
}
impl StickBinding for MouseScroll {
    fn update(&mut self, axes: Vec2, c: &mut Ctx) {
        if axes.y == 0.0 {
            self.leftover = 0.0;
            return;
        }
        // Only the vertical component scrolls, so a mostly sideways push barely scrolls.
        let amount = axes.y * self.wheel_speed * c.dt as f32 + self.leftover;
        let units = amount.trunc();
        self.leftover = amount - units;
        if units != 0.0 {
            c.out.scroll(units as i32);
        }
    }
}

/// Four buttons on a stick: one per direction past `threshold`.
struct DigitalStick {
    neg_x: Box<dyn ButtonBinding>,
    pos_x: Box<dyn ButtonBinding>,
    neg_y: Box<dyn ButtonBinding>,
    pos_y: Box<dyn ButtonBinding>,
    threshold: f32,
    x: i8,
    y: i8,
}
impl DigitalStick {
    fn axis(value: f32, threshold: f32, current: &mut i8, neg: &mut Box<dyn ButtonBinding>, pos: &mut Box<dyn ButtonBinding>, c: &mut Ctx) {
        let next: i8 = if value <= -threshold {
            -1
        } else if value >= threshold {
            1
        } else {
            0
        };
        if next == *current {
            match next {
                -1 => neg.held(c),
                1 => pos.held(c),
                _ => {}
            }
            return;
        }
        match *current {
            -1 => neg.released(c),
            1 => pos.released(c),
            _ => {}
        }
        match next {
            -1 => neg.pressed(c),
            1 => pos.pressed(c),
            _ => {}
        }
        *current = next;
    }
}
impl StickBinding for DigitalStick {
    fn update(&mut self, axes: Vec2, c: &mut Ctx) {
        Self::axis(axes.x, self.threshold, &mut self.x, &mut self.neg_x, &mut self.pos_x, c);
        Self::axis(axes.y, self.threshold, &mut self.y, &mut self.neg_y, &mut self.pos_y, c);
    }
}

struct KeyboardStick;
impl StickBinding for KeyboardStick {
    fn update(&mut self, axes: Vec2, c: &mut Ctx) {
        c.keyboard.update_stick(axes);
    }
}

// ---------------------------------------------------------------------------
// Trigger actions

struct TriggerButton {
    inner: Box<dyn ButtonBinding>,
    threshold: f32,
    down: bool,
}
impl TriggerBinding for TriggerButton {
    fn update(&mut self, value: f32, c: &mut Ctx) {
        if value >= self.threshold && !self.down {
            self.down = true;
            self.inner.pressed(c);
        } else if value < self.threshold && self.down {
            self.down = false;
            self.inner.released(c);
        } else if self.down {
            self.inner.held(c);
        }
    }
}

/// Analog cursor speed scaling: fully pulled = `min_scale` × speed.
struct MouseScaler {
    min_scale: f32,
    was_pressed: bool,
}
impl TriggerBinding for MouseScaler {
    fn update(&mut self, value: f32, c: &mut Ctx) {
        let pressed = value > 0.0;
        if pressed || self.was_pressed {
            *c.mouse_scale = 1.0 - (1.0 - self.min_scale) * value;
            self.was_pressed = pressed;
        }
    }
}

// ---------------------------------------------------------------------------
// Construction from command strings

fn parse_keys(spec: &str) -> Result<Vec<Key>, String> {
    spec.split('+').map(|k| Key::parse(k).ok_or_else(|| format!("unknown key '{k}'"))).collect()
}

fn key_button(spec: &str, repeat: bool, cfg: &BuildConfig) -> Result<Box<dyn ButtonBinding>, String> {
    let keys = parse_keys(spec)?;
    let b: Box<dyn ButtonBinding> = Box::new(KeyHold { keys });
    Ok(if repeat { Box::new(Repeating::new(b, cfg)) } else { b })
}

fn mouse_button(name: &str) -> Option<MouseButton> {
    Some(match name {
        "left" => MouseButton::Left,
        "right" => MouseButton::Right,
        "middle" => MouseButton::Middle,
        "xbutton1" => MouseButton::Back,
        "xbutton2" => MouseButton::Forward,
        _ => return None,
    })
}

pub fn build_button(command: &str, cfg: &BuildConfig) -> Result<Box<dyn ButtonBinding>, String> {
    let toks = tokenize(command);
    let Some(head) = toks.first() else { return Err("empty command".into()) };
    let args: Vec<String> = toks[1..].to_vec();
    let lower: Vec<String> = args.iter().map(|a| a.to_ascii_lowercase()).collect();
    match head.to_ascii_lowercase().as_str() {
        "null" | "none" => Ok(Box::new(Nop)),
        "key" => {
            let Some(spec) = args.first() else { return Err("key needs a key name".into()) };
            match lower.get(1).map(String::as_str) {
                None => key_button(spec, true, cfg),
                Some("norepeat") if args.len() == 2 => key_button(spec, false, cfg),
                _ => Err("a key button takes one key (use + for chords) and optional 'norepeat'".into()),
            }
        }
        "str" => {
            let Some(text) = args.first() else { return Err("str needs some text".into()) };
            let b: Box<dyn ButtonBinding> = Box::new(TypeText(text.clone()));
            Ok(if lower.get(1).map(String::as_str) == Some("norepeat") { b } else { Box::new(Repeating::new(b, cfg)) })
        }
        "mouse" => match lower.first().map(String::as_str) {
            Some("scroll") => {
                let units = match lower.get(1).map(String::as_str) {
                    Some("up") => WHEEL_NOTCH,
                    Some("down") => -WHEEL_NOTCH,
                    _ => return Err("use 'mouse scroll up' or 'mouse scroll down'".into()),
                };
                let b: Box<dyn ButtonBinding> = Box::new(ScrollStep(units));
                Ok(if args.len() > 2 { b } else { Box::new(Repeating::new(b, cfg)) })
            }
            Some("scaler") => Ok(Box::new(ButtonAsTrigger(build_trigger(command, cfg)?))),
            Some(name) => mouse_button(name)
                .map(|b| Box::new(MouseClick(b)) as Box<dyn ButtonBinding>)
                .ok_or_else(|| format!("unknown mouse button '{name}'")),
            None => Err("mouse needs an argument".into()),
        },
        "modifier" => {
            let mut mods = Mods::NONE;
            for a in &lower {
                mods |= Mods::from_name(a).ok_or_else(|| format!("unknown layer '{a}' (use back, alt1 … alt7)"))?;
            }
            if mods.is_none() {
                return Err("modifier needs a layer name (back, alt1 … alt7)".into());
            }
            Ok(Box::new(Modifier(mods)))
        }
        "virtualkeyboard" => match lower.first().map(String::as_str) {
            Some("show") => Ok(Box::new(Emit(Event::ShowKeyboard))),
            Some("hide") => Ok(Box::new(Emit(Event::HideKeyboard))),
            Some("language") => Ok(Box::new(Emit(Event::CycleKeyboardPage))),
            Some("select") => Ok(Box::new(KeyboardSelect { cfg: *cfg, active: None })),
            Some("shift") => Ok(Box::new(KeyboardModifier(KbModifier::Shift))),
            Some("altgr") => Ok(Box::new(KeyboardModifier(KbModifier::Symbols))),
            other => Err(format!("unknown virtualkeyboard action {other:?}")),
        },
        "cmd" => build_command(&args, &lower),
        "diacritic" => Err("diacritic bindings are not supported yet".into()),
        other => Err(format!("unknown command '{other}'")),
    }
}

fn build_command(args: &[String], lower: &[String]) -> Result<Box<dyn ButtonBinding>, String> {
    match lower.first().map(String::as_str) {
        Some("process") => {
            let Some(program) = args.get(1) else { return Err("process needs a program or URL".into()) };
            Ok(Box::new(Emit(Event::Launch { program: program.clone(), args: args[2..].to_vec() })))
        }
        Some("keycombo") => {
            let keys =
                args[1..].iter().map(|k| Key::parse(k).ok_or_else(|| format!("unknown key '{k}'"))).collect::<Result<Vec<_>, _>>()?;
            if keys.is_empty() {
                return Err("keyCombo needs at least one key".into());
            }
            Ok(Box::new(KeyCombo { keys }))
        }
        Some("turnoffcontroller") => Ok(Box::new(Emit(Event::TurnOffController))),
        Some("togglehelp") => Ok(Box::new(Emit(Event::ToggleHelp))),
        Some("virtualkeyboard") => match lower.get(1).map(String::as_str) {
            Some("show") => Ok(Box::new(Emit(Event::ShowKeyboard))),
            Some("hide") => Ok(Box::new(Emit(Event::HideKeyboard))),
            Some("language") => Ok(Box::new(Emit(Event::CycleKeyboardPage))),
            _ => Err("use cmd virtualkeyboard show|hide|language".into()),
        },
        other => Err(format!("unknown cmd {other:?}")),
    }
}

pub fn build_stick(command: &str, cfg: &BuildConfig) -> Result<Box<dyn StickBinding>, String> {
    let toks = tokenize(command);
    let Some(head) = toks.first() else { return Err("empty command".into()) };
    let args: Vec<String> = toks[1..].to_vec();
    let lower: Vec<String> = args.iter().map(|a| a.to_ascii_lowercase()).collect();
    match head.to_ascii_lowercase().as_str() {
        "null" | "none" => Ok(Box::new(Nop)),
        "mouse" => match lower.first().map(String::as_str) {
            Some("movement") => {
                let inverted = lower.get(1).map(String::as_str) == Some("inverted");
                Ok(Box::new(MouseMove { cfg: cfg.mouse, y_sign: if inverted { 1.0 } else { -1.0 }, accel: 0.0, leftover: (0.0, 0.0) }))
            }
            Some("scroll") => Ok(Box::new(MouseScroll { wheel_speed: cfg.mouse.wheel_speed, leftover: 0.0 })),
            other => Err(format!("unknown mouse stick action {other:?}")),
        },
        "key" | "str" => {
            if args.len() < 4 {
                return Err("a stick needs 4 keys: up down left right".into());
            }
            let mut repeat = true;
            let mut threshold = 0.4f32;
            for a in &lower[4..] {
                if a == "norepeat" {
                    repeat = false;
                } else if let Ok(t) = a.parse::<f32>() {
                    threshold = t;
                } else {
                    return Err(format!("unexpected '{a}' (expected 'norepeat' or a threshold)"));
                }
            }
            let mk = |s: &str| -> Result<Box<dyn ButtonBinding>, String> {
                if head.eq_ignore_ascii_case("str") {
                    let b: Box<dyn ButtonBinding> = Box::new(TypeText(s.to_string()));
                    Ok(if repeat { Box::new(Repeating::new(b, cfg)) } else { b })
                } else {
                    key_button(s, repeat, cfg)
                }
            };
            Ok(Box::new(DigitalStick {
                pos_y: mk(&args[0])?,
                neg_y: mk(&args[1])?,
                neg_x: mk(&args[2])?,
                pos_x: mk(&args[3])?,
                threshold,
                x: 0,
                y: 0,
            }))
        }
        "virtualkeyboard" if lower.first().map(String::as_str) == Some("move") => Ok(Box::new(KeyboardStick)),
        other => Err(format!("'{other}' cannot be bound to a stick")),
    }
}

pub fn build_trigger(command: &str, cfg: &BuildConfig) -> Result<Box<dyn TriggerBinding>, String> {
    let toks = tokenize(command);
    let lower: Vec<String> = toks.iter().map(|a| a.to_ascii_lowercase()).collect();
    if lower.first().map(String::as_str) == Some("mouse") && lower.get(1).map(String::as_str) == Some("scaler") {
        let min_scale =
            lower.get(2).and_then(|s| s.parse::<f32>().ok()).ok_or("mouse scaler needs a scale factor, e.g. 'mouse scaler 0.5'")?;
        return Ok(Box::new(MouseScaler { min_scale, was_pressed: false }));
    }
    Ok(Box::new(TriggerButton { inner: build_button(command, cfg)?, threshold: cfg.trigger_threshold, down: false }))
}

/// Validate a command for an input kind without keeping the result.
pub fn validate(kind: InputKind, command: &str) -> Result<(), String> {
    let cfg = BuildConfig::default();
    match kind {
        InputKind::Button => build_button(command, &cfg).map(|_| ()),
        InputKind::Stick => build_stick(command, &cfg).map(|_| ()),
        InputKind::Trigger => build_trigger(command, &cfg).map(|_| ()),
    }
}

// ---------------------------------------------------------------------------
// Binding sets

struct ButtonEntry {
    button: Buttons,
    mods: Mods,
    binding: Box<dyn ButtonBinding>,
    is_down: bool,
    was_pressed: bool,
}

struct AxisEntry<B: ?Sized> {
    mods: Mods,
    binding: Box<B>,
}

/// A compiled profile.
pub struct RuntimeBindings {
    buttons: Vec<ButtonEntry>,
    left_stick: Vec<AxisEntry<dyn StickBinding>>,
    right_stick: Vec<AxisEntry<dyn StickBinding>>,
    left_trigger: Vec<AxisEntry<dyn TriggerBinding>>,
    right_trigger: Vec<AxisEntry<dyn TriggerBinding>>,
}

impl RuntimeBindings {
    /// Compile bindings. Later bindings for the same input + layer replace
    /// earlier ones. Returns per-binding errors alongside the result.
    pub fn build(name: &str, bindings: &[Binding], cfg: &BuildConfig) -> (RuntimeBindings, Vec<String>) {
        let mut errors = Vec::new();
        log::debug!("compiling profile '{name}' ({} bindings)", bindings.len());
        let mut rt = RuntimeBindings {
            buttons: Vec::new(),
            left_stick: Vec::new(),
            right_stick: Vec::new(),
            left_trigger: Vec::new(),
            right_trigger: Vec::new(),
        };
        // Keep only the last binding per (input, mods).
        let mut effective: Vec<&Binding> = Vec::new();
        for b in bindings.iter().rev() {
            if !effective.iter().any(|e| e.input == b.input && e.mods == b.mods) {
                effective.push(b);
            }
        }
        effective.reverse();

        for b in effective {
            let label = format!("{} {}", b.mods.to_names(), b.input.directive()).trim().to_string();
            match b.input.kind() {
                InputKind::Button => match build_button(&b.command, cfg) {
                    Ok(binding) => rt.buttons.push(ButtonEntry {
                        button: b.input.button().unwrap_or_default(),
                        mods: b.mods,
                        binding,
                        is_down: false,
                        was_pressed: false,
                    }),
                    Err(e) => errors.push(format!("{label}: {e}")),
                },
                InputKind::Stick => match build_stick(&b.command, cfg) {
                    Ok(binding) => {
                        let list = if b.input == Input::LeftStick { &mut rt.left_stick } else { &mut rt.right_stick };
                        list.push(AxisEntry { mods: b.mods, binding });
                    }
                    Err(e) => errors.push(format!("{label}: {e}")),
                },
                InputKind::Trigger => match build_trigger(&b.command, cfg) {
                    Ok(binding) => {
                        let list = if b.input == Input::LeftTrigger { &mut rt.left_trigger } else { &mut rt.right_trigger };
                        list.push(AxisEntry { mods: b.mods, binding });
                    }
                    Err(e) => errors.push(format!("{label}: {e}")),
                },
            }
        }
        // Group by button, highest layer first so layered bindings win.
        rt.buttons.sort_by(|a, b| a.button.0.cmp(&b.button.0).then(b.mods.cmp(&a.mods)));
        for list in [&mut rt.left_stick, &mut rt.right_stick] {
            list.sort_by_key(|e| std::cmp::Reverse(e.mods));
        }
        for list in [&mut rt.left_trigger, &mut rt.right_trigger] {
            list.sort_by_key(|e| std::cmp::Reverse(e.mods));
        }
        (rt, errors)
    }

    /// Mark buttons that are already held as down so switching profiles does
    /// not fire them.
    pub fn set_initial_buttons(&mut self, held: Buttons) {
        for e in &mut self.buttons {
            if held.intersects(e.button) {
                e.is_down = true;
            }
        }
    }

    pub fn update(&mut self, pad: &PadState, mods: Mods, c: &mut Ctx) {
        // Buttons: for each physical button the highest active layer wins.
        let mut last_button = Buttons::NONE;
        let mut last_mods: Option<Mods> = None;
        for e in &mut self.buttons {
            let layer_ok = e.mods.is_none() || e.mods.intersects(mods);
            let not_shadowed = last_button != e.button || last_mods == Some(e.mods);
            let active = not_shadowed && pad.buttons.intersects(e.button) && layer_ok;
            update_button(e, active, c);
            if active {
                last_button = e.button;
                last_mods = Some(e.mods);
            }
        }
        update_sticks(&mut self.left_stick, pad.left_stick, mods, c);
        update_sticks(&mut self.right_stick, pad.right_stick, mods, c);
        update_triggers(&mut self.left_trigger, pad.left_trigger, mods, c);
        update_triggers(&mut self.right_trigger, pad.right_trigger, mods, c);
    }

    pub fn release_all(&mut self, c: &mut Ctx) {
        for e in &mut self.buttons {
            update_button(e, false, c);
        }
        for e in self.left_stick.iter_mut().chain(self.right_stick.iter_mut()) {
            e.binding.update(Vec2::ZERO, c);
        }
        for e in self.left_trigger.iter_mut().chain(self.right_trigger.iter_mut()) {
            e.binding.update(0.0, c);
        }
    }
}

fn update_button(e: &mut ButtonEntry, should_be_down: bool, c: &mut Ctx) {
    if e.was_pressed && should_be_down {
        e.binding.held(c);
    } else if e.is_down && !should_be_down {
        if e.was_pressed {
            e.binding.released(c);
        }
        e.is_down = false;
        e.was_pressed = false;
    } else if !e.is_down && should_be_down {
        e.binding.pressed(c);
        e.is_down = true;
        e.was_pressed = true;
    }
}

fn update_sticks(list: &mut [AxisEntry<dyn StickBinding>], axes: Vec2, mods: Mods, c: &mut Ctx) {
    let mut chosen: Option<Mods> = None;
    for e in list {
        let layer_ok = e.mods.is_none() || e.mods.intersects(mods);
        if layer_ok && chosen.is_none_or(|m| m == e.mods) {
            e.binding.update(axes, c);
            chosen = Some(e.mods);
        } else {
            e.binding.update(Vec2::ZERO, c);
        }
    }
}

fn update_triggers(list: &mut [AxisEntry<dyn TriggerBinding>], value: f32, mods: Mods, c: &mut Ctx) {
    let mut chosen: Option<Mods> = None;
    for e in list {
        let layer_ok = e.mods.is_none() || e.mods.intersects(mods);
        if layer_ok && chosen.is_none_or(|m| m == e.mods) {
            e.binding.update(value, c);
            chosen = Some(e.mods);
        } else {
            e.binding.update(0.0, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::default_desktop_profile;

    #[derive(Default)]
    struct Recorder {
        log: Vec<String>,
    }
    impl Output for Recorder {
        fn key(&mut self, key: Key, down: bool) {
            self.log.push(format!("key {key:?} {down}"));
        }
        fn button(&mut self, b: MouseButton, down: bool) {
            self.log.push(format!("btn {b:?} {down}"));
        }
        fn move_relative(&mut self, dx: i32, dy: i32) {
            self.log.push(format!("move {dx} {dy}"));
        }
        fn scroll(&mut self, units: i32) {
            self.log.push(format!("scroll {units}"));
        }
        fn type_char(&mut self, c: char) {
            self.log.push(format!("type {c}"));
        }
        fn backend_name(&self) -> &'static str {
            "test"
        }
    }

    struct Harness {
        out: Recorder,
        kb: VirtualKeyboard,
        events: Vec<Event>,
        scale: f32,
        mods: Mods,
        now: f64,
    }

    impl Harness {
        fn new() -> Self {
            Self { out: Recorder::default(), kb: VirtualKeyboard::default(), events: vec![], scale: 1.0, mods: Mods::NONE, now: 0.0 }
        }
        fn tick(&mut self, rt: &mut RuntimeBindings, pad: PadState) {
            self.now += 0.01;
            let mut next = Mods::NONE;
            let current = self.mods;
            let mut c = Ctx {
                out: &mut self.out,
                now: self.now,
                dt: 0.01,
                next_mods: &mut next,
                mouse_scale: &mut self.scale,
                keyboard: &mut self.kb,
                events: &mut self.events,
            };
            rt.update(&pad, current, &mut c);
            self.mods = next;
        }
    }

    fn pad(buttons: Buttons) -> PadState {
        PadState { connected: true, buttons, ..Default::default() }
    }

    #[test]
    fn default_profiles_compile_cleanly() {
        let p = default_desktop_profile();
        let (_, errors) = RuntimeBindings::build("d", &p.bindings, &BuildConfig::default());
        assert!(errors.is_empty(), "{errors:?}");
        let k = crate::profile::default_keyboard_profile();
        let (_, errors) = RuntimeBindings::build("k", &k.bindings, &BuildConfig::default());
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn back_layer_shadows_base_binding() {
        let p = default_desktop_profile();
        let (mut rt, _) = RuntimeBindings::build("d", &p.bindings, &BuildConfig::default());
        let mut h = Harness::new();
        // Hold Back for a tick so the layer becomes active, then press B.
        h.tick(&mut rt, pad(Buttons::BACK));
        h.tick(&mut rt, pad(Buttons::BACK | Buttons::B));
        h.tick(&mut rt, pad(Buttons::BACK));
        assert_eq!(h.out.log, vec!["key Escape true", "key Escape false"]);
    }

    #[test]
    fn base_binding_fires_without_layer() {
        let p = default_desktop_profile();
        let (mut rt, _) = RuntimeBindings::build("d", &p.bindings, &BuildConfig::default());
        let mut h = Harness::new();
        h.tick(&mut rt, pad(Buttons::A));
        h.tick(&mut rt, pad(Buttons::NONE));
        assert_eq!(h.out.log, vec!["btn Left true", "btn Left false"]);
    }

    #[test]
    fn key_repeats_after_delay() {
        let bindings = vec![Binding::new(Input::DPadDown, "key down")];
        let cfg = BuildConfig { repeat_delay: 0.05, repeat_interval: 0.02, ..Default::default() };
        let (mut rt, _) = RuntimeBindings::build("t", &bindings, &cfg);
        let mut h = Harness::new();
        for _ in 0..10 {
            h.tick(&mut rt, pad(Buttons::DPAD_DOWN));
        }
        let presses = h.out.log.iter().filter(|l| *l == "key Down true").count();
        assert!(presses >= 3, "{:?}", h.out.log);
    }

    #[test]
    fn mouse_moves_and_accumulates_subpixels() {
        let bindings = vec![Binding::new(Input::LeftStick, "mouse movement")];
        let (mut rt, _) = RuntimeBindings::build("t", &bindings, &BuildConfig::default());
        let mut h = Harness::new();
        let mut p = pad(Buttons::NONE);
        p.left_stick = Vec2::new(0.5, 0.0);
        for _ in 0..10 {
            h.tick(&mut rt, p);
        }
        let total: i32 =
            h.out.log.iter().filter_map(|l| l.strip_prefix("move ")).map(|s| s.split(' ').next().unwrap().parse::<i32>().unwrap()).sum();
        // 600 px/s * 0.5 * 0.1 s = 30 px
        assert!((29..=30).contains(&total), "{total}");
    }

    #[test]
    fn stick_up_moves_cursor_up() {
        let bindings = vec![Binding::new(Input::LeftStick, "mouse movement")];
        let (mut rt, _) = RuntimeBindings::build("t", &bindings, &BuildConfig::default());
        let mut h = Harness::new();
        let mut p = pad(Buttons::NONE);
        p.left_stick = Vec2::new(0.0, 1.0);
        h.tick(&mut rt, p);
        assert!(h.out.log[0].starts_with("move 0 -"), "{:?}", h.out.log);
    }

    #[test]
    fn sideways_push_does_not_scroll() {
        let bindings = vec![Binding::new(Input::RightStick, "mouse scroll")];
        let (mut rt, _) = RuntimeBindings::build("t", &bindings, &BuildConfig::default());
        let mut h = Harness::new();
        let mut p = pad(Buttons::NONE);
        p.right_stick = Vec2::new(1.0, 0.001);
        for _ in 0..10 {
            h.tick(&mut rt, p);
        }
        assert!(h.out.log.is_empty(), "{:?}", h.out.log);
    }

    #[test]
    fn held_buttons_do_not_fire_after_profile_switch() {
        let p = default_desktop_profile();
        let (mut rt, _) = RuntimeBindings::build("d", &p.bindings, &BuildConfig::default());
        let mut h = Harness::new();
        // Back and B were already held when this profile became active.
        rt.set_initial_buttons(Buttons::BACK | Buttons::B);
        h.tick(&mut rt, pad(Buttons::BACK | Buttons::B));
        h.tick(&mut rt, pad(Buttons::BACK | Buttons::B));
        assert!(h.out.log.is_empty(), "{:?}", h.out.log);
        // Releasing and pressing again works normally.
        h.tick(&mut rt, pad(Buttons::NONE));
        h.tick(&mut rt, pad(Buttons::B));
        assert_eq!(h.out.log, vec!["key Backspace true"]);
    }

    #[test]
    fn rejects_bad_commands() {
        assert!(validate(InputKind::Button, "key notakey").is_err());
        assert!(validate(InputKind::Stick, "mouse left").is_err());
        assert!(validate(InputKind::Trigger, "mouse scaler 0.5").is_ok());
        assert!(validate(InputKind::Stick, "key W S A D norepeat").is_ok());
    }
}
