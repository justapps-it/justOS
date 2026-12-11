//! The Android part: an `Activity` whose screen is built in code from
//! `TextView`, `Button`, `EditText`, `CheckBox`, `ProgressBar` and
//! `LinearLayout`, with click listeners, `Toast`, `Log` and `Handler`
//! timers.
//!
//! This module keeps the screen as a tree of objects; the program that runs
//! the interpreter draws it and passes clicks and typing back
//! ([`Vm::click`], [`Vm::type_text`]).

use crate::res::{Element, Value};
use crate::{java_name, new_ref, Inst, JResult, Native, Obj, Ref, Val, Vm};
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

const ACTIVITY: &str = "Landroid/app/Activity;";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    Plain,
    Text,
    Button,
    Edit,
    Check,
    Group,
    Progress,
    Image,
}

#[derive(Debug)]
pub struct View {
    pub kind: ViewKind,
    pub id: i32,
    pub text: String,
    pub hint: String,
    /// In sp; 0 is the default (14).
    pub text_size: f32,
    pub text_color: Option<u32>,
    pub bg: Option<u32>,
    pub children: Vec<Ref>,
    pub on_click: Val,
    pub on_checked: Val,
    pub vertical: bool,
    /// 0 visible, 4 invisible, 8 gone.
    pub visibility: i32,
    pub enabled: bool,
    pub checked: bool,
    pub gravity: i32,
    pub padding: [i32; 4],
    pub progress: i32,
    pub max: i32,
    pub bold: bool,
    pub tag: Val,
    /// `android:onClick` in a layout: the activity's method to call.
    pub on_click_method: Option<String>,
}

impl View {
    pub fn new(kind: ViewKind) -> View {
        View {
            kind,
            id: -1,
            text: String::new(),
            hint: String::new(),
            text_size: 0.0,
            text_color: None,
            bg: None,
            children: Vec::new(),
            on_click: Val::NULL,
            on_checked: Val::NULL,
            vertical: false,
            visibility: 0,
            enabled: true,
            checked: false,
            gravity: 0,
            padding: [0; 4],
            progress: 0,
            max: 100,
            bold: false,
            tag: Val::NULL,
            on_click_method: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct Activity;

pub struct Timer {
    /// Uptime in milliseconds.
    pub due: u64,
    pub run: Val,
}

/// What the program shows.
#[derive(Default)]
pub struct Ui {
    pub activity: Option<Ref>,
    pub content: Option<Ref>,
    pub title: Option<String>,
    /// Toasts not shown yet (text, milliseconds).
    pub toasts: Vec<(String, u64)>,
    pub timers: Vec<Timer>,
    /// `finish()` was called.
    pub finished: bool,
    /// Something on the screen changed.
    pub dirty: bool,
    next_id: i32,
}

/// Library classes as a program may name them (AndroidX and support
/// libraries included): the class this module implements.
pub fn alias(class: &str) -> Option<&'static str> {
    Some(match class {
        "Landroidx/appcompat/app/AppCompatActivity;"
        | "Landroidx/activity/ComponentActivity;"
        | "Landroidx/core/app/ComponentActivity;"
        | "Landroidx/fragment/app/FragmentActivity;"
        | "Landroid/support/v7/app/AppCompatActivity;"
        | "Landroid/support/v4/app/FragmentActivity;"
        | "Landroid/app/ListActivity;" => ACTIVITY,
        "Landroidx/appcompat/widget/AppCompatTextView;" => "Landroid/widget/TextView;",
        "Landroidx/appcompat/widget/AppCompatButton;" | "Lcom/google/android/material/button/MaterialButton;" => "Landroid/widget/Button;",
        "Landroidx/appcompat/widget/AppCompatEditText;" => "Landroid/widget/EditText;",
        "Landroidx/appcompat/widget/AppCompatCheckBox;" => "Landroid/widget/CheckBox;",
        "Landroidx/appcompat/widget/SwitchCompat;" => "Landroid/widget/Switch;",
        "Landroidx/appcompat/widget/AppCompatImageView;" => "Landroid/widget/ImageView;",
        "Lcom/google/android/material/textfield/TextInputEditText;" => "Landroid/widget/EditText;",
        "Landroidx/appcompat/widget/LinearLayoutCompat;" => "Landroid/widget/LinearLayout;",
        "Landroidx/constraintlayout/widget/ConstraintLayout;"
        | "Landroidx/coordinatorlayout/widget/CoordinatorLayout;"
        | "Landroidx/cardview/widget/CardView;"
        | "Lcom/google/android/material/card/MaterialCardView;"
        | "Lcom/google/android/material/textfield/TextInputLayout;" => "Landroid/widget/FrameLayout;",
        "Landroidx/core/widget/NestedScrollView;" => "Landroid/widget/ScrollView;",
        _ => return None,
    })
}

fn kind_of(class: &str) -> Option<ViewKind> {
    Some(match class {
        "Landroid/view/View;" | "Landroid/widget/Space;" => ViewKind::Plain,
        "Landroid/widget/TextView;" => ViewKind::Text,
        "Landroid/widget/Button;" | "Landroid/widget/ImageButton;" => ViewKind::Button,
        "Landroid/widget/EditText;" | "Landroid/widget/AutoCompleteTextView;" => ViewKind::Edit,
        "Landroid/widget/CheckBox;" | "Landroid/widget/Switch;" | "Landroid/widget/ToggleButton;" | "Landroid/widget/RadioButton;" | "Landroid/widget/CompoundButton;" => {
            ViewKind::Check
        }
        "Landroid/widget/LinearLayout;"
        | "Landroid/widget/FrameLayout;"
        | "Landroid/widget/RelativeLayout;"
        | "Landroid/widget/ScrollView;"
        | "Landroid/widget/HorizontalScrollView;"
        | "Landroid/widget/GridLayout;"
        | "Landroid/widget/TableLayout;"
        | "Landroid/widget/TableRow;"
        | "Landroid/widget/RadioGroup;"
        | "Landroid/view/ViewGroup;" => ViewKind::Group,
        "Landroid/widget/ProgressBar;" | "Landroid/widget/SeekBar;" => ViewKind::Progress,
        "Landroid/widget/ImageView;" => ViewKind::Image,
        _ => return None,
    })
}

pub(crate) fn supertypes(class: &str) -> &'static [&'static str] {
    match class {
        "Landroid/app/Activity;" => &["Landroid/content/ContextWrapper;"],
        "Landroid/content/ContextWrapper;" => &["Landroid/content/Context;"],
        "Landroid/widget/Button;" | "Landroid/widget/EditText;" | "Landroid/widget/CompoundButton;" => &["Landroid/widget/TextView;"],
        "Landroid/widget/CheckBox;" | "Landroid/widget/Switch;" | "Landroid/widget/ToggleButton;" | "Landroid/widget/RadioButton;" => &["Landroid/widget/CompoundButton;"],
        "Landroid/widget/SeekBar;" => &["Landroid/widget/ProgressBar;"],
        "Landroid/widget/ImageButton;" => &["Landroid/widget/ImageView;"],
        "Landroid/widget/RadioGroup;" | "Landroid/widget/TableRow;" | "Landroid/widget/TableLayout;" => &["Landroid/widget/LinearLayout;"],
        "Landroid/widget/LinearLayout;"
        | "Landroid/widget/FrameLayout;"
        | "Landroid/widget/RelativeLayout;"
        | "Landroid/widget/GridLayout;" => &["Landroid/view/ViewGroup;"],
        "Landroid/widget/ScrollView;" | "Landroid/widget/HorizontalScrollView;" => &["Landroid/widget/FrameLayout;"],
        "Landroid/widget/TextView;" | "Landroid/widget/ImageView;" | "Landroid/widget/ProgressBar;" | "Landroid/view/ViewGroup;" | "Landroid/widget/Space;" => {
            &["Landroid/view/View;"]
        }
        _ => &[],
    }
}

pub(crate) fn new_native(class: &str) -> Option<Native> {
    if let Some(k) = kind_of(class) {
        let mut v = View::new(k);
        // ScrollView and the other containers stack their children.
        v.vertical = class != "Landroid/widget/LinearLayout;" && class != "Landroid/widget/TableRow;";
        return Some(Native::View(v));
    }
    Some(match class {
        ACTIVITY => Native::Activity(Activity),
        "Landroid/widget/Toast;" => Native::Toast(String::new()),
        "Landroid/os/Handler;" => Native::Handler,
        _ => return None,
    })
}

pub(crate) fn static_field(vm: &mut Vm, class: &str, name: &str) -> Option<Val> {
    Some(match (class, name) {
        ("Landroid/os/Build$VERSION;", "SDK_INT") => Val::int(23),
        ("Landroid/os/Build$VERSION;", "RELEASE") => vm.jstring("6.0".into()),
        ("Landroid/os/Build;", "MODEL" | "DEVICE" | "PRODUCT") => vm.jstring("justOS".into()),
        ("Landroid/os/Build;", "MANUFACTURER" | "BRAND") => vm.jstring("justOS".into()),
        _ => return None,
    })
}

pub(crate) fn construct(vm: &mut Vm, _class: &str, sig: &str, this: &Val, args: &[Val]) -> JResult<()> {
    // Views take a Context (and attributes); handlers a Looper.
    if sig == "(Landroid/content/Context;Ljava/lang/CharSequence;I)V" {
        let s = vm.to_jstring(&args[1])?;
        if let Val::R(o) = this {
            if let Obj::Inst(Inst { native: Native::Toast(t), .. }) = &mut *o.borrow_mut() {
                *t = s;
            }
        }
    }
    Ok(())
}

/// The view inside an object, if it has one.
pub fn view(o: &Ref) -> Option<core::cell::Ref<'_, View>> {
    core::cell::Ref::filter_map(o.borrow(), |x| match x {
        Obj::Inst(Inst { native: Native::View(v), .. }) => Some(v),
        _ => None,
    })
    .ok()
}

fn with_view<R>(o: &Ref, f: impl FnOnce(&mut View) -> R) -> Option<R> {
    match &mut *o.borrow_mut() {
        Obj::Inst(Inst { native: Native::View(v), .. }) => Some(f(v)),
        _ => None,
    }
}

/// The view with `id` in the tree under `root`.
fn find(root: &Ref, id: i32) -> Option<Ref> {
    let children = {
        let v = view(root)?;
        if v.id == id {
            return Some(root.clone());
        }
        v.children.clone()
    };
    children.iter().find_map(|c| find(c, id))
}

/// `#RRGGBB`, `#AARRGGBB` or a colour name, as `Color.parseColor`.
fn parse_color(s: &str) -> Option<u32> {
    if let Some(hex) = s.strip_prefix('#') {
        let v = u32::from_str_radix(hex, 16).ok()?;
        return match hex.len() {
            6 => Some(0xFF00_0000 | v),
            8 => Some(v),
            _ => None,
        };
    }
    Some(match s.to_ascii_lowercase().as_str() {
        "black" => 0xFF00_0000,
        "white" => 0xFFFF_FFFF,
        "red" => 0xFFFF_0000,
        "green" => 0xFF00_FF00,
        "blue" => 0xFF00_00FF,
        "yellow" => 0xFFFF_FF00,
        "cyan" | "aqua" => 0xFF00_FFFF,
        "magenta" | "fuchsia" => 0xFFFF_00FF,
        "gray" | "grey" => 0xFF88_8888,
        "lightgray" | "lightgrey" => 0xFFCC_CCCC,
        "darkgray" | "darkgrey" => 0xFF44_4444,
        "transparent" => 0,
        _ => return None,
    })
}

pub(crate) fn static_method(vm: &mut Vm, class: &str, name: &str, sig: &str, args: &[Val]) -> JResult<Option<Val>> {
    let a0 = args.first().cloned().unwrap_or(Val::NULL);
    Ok(Some(match class {
        "Landroid/util/Log;" => {
            let level = match name {
                "v" => 'V',
                "d" => 'D',
                "i" => 'I',
                "w" => 'W',
                "e" => 'E',
                "wtf" => 'A',
                _ => return Ok(None),
            };
            let tag = vm.to_jstring(&a0)?;
            let msg = match args.get(1) {
                Some(m) if Vm::str_of(m).is_some() || m.is_null() => vm.to_jstring(m)?,
                Some(t) => vm.describe(&t.as_ref().cloned().unwrap_or_else(|| new_ref(Obj::Str(String::new())))),
                None => String::new(),
            };
            vm.host.write(&format!("{level}/{tag}: {msg}\n"), true);
            Val::int(0)
        }
        "Landroid/widget/Toast;" if name == "makeText" => {
            let text = if sig.contains(";II)") { vm.res_string(args[1].i())? } else { vm.to_jstring(&args[1])? };
            let o = new_ref(Obj::Inst(Inst { class: Rc::from("Landroid/widget/Toast;"), fields: BTreeMap::new(), native: Native::Toast(text) }));
            if let Obj::Inst(i) = &mut *o.borrow_mut() {
                i.fields.insert(Rc::from("$long"), Val::bool(args.get(2).is_some_and(|d| d.i() == 1)));
            }
            Val::R(o)
        }
        "Landroid/os/Looper;" => match name {
            "getMainLooper" | "myLooper" => Val::R(new_ref(Obj::Inst(Inst { class: Rc::from(class), fields: BTreeMap::new(), native: Native::None }))),
            "prepare" | "loop" => Val::NULL,
            _ => return Ok(None),
        },
        "Landroid/text/TextUtils;" => match name {
            "isEmpty" => Val::bool(a0.is_null() || Vm::str_of(&a0).is_some_and(|s| s.is_empty())),
            "equals" => Val::bool(vm.jequals(&a0, &args[1])? || (a0.is_null() && args[1].is_null())),
            "join" => vm.call_static("Ljava/lang/String;", "join", "(Ljava/lang/CharSequence;[Ljava/lang/CharSequence;)Ljava/lang/String;", args.to_vec())?,
            _ => return Ok(None),
        },
        "Landroid/graphics/Color;" => match name {
            "rgb" => Val::int((0xFF00_0000 | (args[0].i() as u32 & 0xFF) << 16 | (args[1].i() as u32 & 0xFF) << 8 | (args[2].i() as u32 & 0xFF)) as i32),
            "argb" => Val::int(((args[0].i() as u32 & 0xFF) << 24 | (args[1].i() as u32 & 0xFF) << 16 | (args[2].i() as u32 & 0xFF) << 8 | (args[3].i() as u32 & 0xFF)) as i32),
            "parseColor" => {
                let s = Vm::str_of(&a0).unwrap_or_default();
                match parse_color(&s) {
                    Some(c) => Val::int(c as i32),
                    None => return vm.throw("Ljava/lang/IllegalArgumentException;", "Unknown color"),
                }
            }
            "red" => Val::int(a0.i() >> 16 & 0xFF),
            "green" => Val::int(a0.i() >> 8 & 0xFF),
            "blue" => Val::int(a0.i() & 0xFF),
            "alpha" => Val::int((a0.i() as u32 >> 24) as i32),
            _ => return Ok(None),
        },
        "Landroid/os/SystemClock;" => match name {
            "uptimeMillis" | "elapsedRealtime" | "currentThreadTimeMillis" => Val::long(vm.host.uptime_ms() as i64),
            "sleep" => {
                vm.host.sleep(a0.j().max(0) as u64);
                Val::NULL
            }
            _ => return Ok(None),
        },
        INFLATER if name == "from" => plain(INFLATER),
        "Landroid/view/View;" if name == "inflate" => inflate_into(vm, args[1].i(), &args[2], !args[2].is_null())?,
        "Landroid/view/View;" if name == "generateViewId" => {
            vm.ui.next_id += 1;
            Val::int(0x0100_0000 + vm.ui.next_id)
        }
        _ => return Ok(None),
    }))
}

pub(crate) fn method(vm: &mut Vm, o: &Ref, _class: &str, name: &str, sig: &str, args: &[Val]) -> JResult<Option<Val>> {
    let a0 = args.first().cloned().unwrap_or(Val::NULL);
    let this = Val::R(o.clone());
    let which = match &*o.borrow() {
        Obj::Inst(i) => match &i.native {
            Native::View(_) => 1,
            Native::Activity(_) => 2,
            Native::Toast(_) => 3,
            Native::Handler => 4,
            _ => 0,
        },
        _ => 0,
    };
    let cls = Vm::class_of(o);
    if &*cls == RESOURCES || &*cls == INFLATER || which == 1 || which == 2 {
        if let Some(v) = res_method(vm, &cls, name, sig, args)? {
            return Ok(Some(v));
        }
    }
    let now = vm.host.uptime_ms();
    Ok(Some(match which {
        1 => {
            let changed = |vm: &mut Vm| vm.ui.dirty = true;
            match name {
                "setText" | "append" | "setHint" => {
                    let s = if sig.starts_with("(I") { vm.res_string(a0.i())? } else { vm.to_jstring(&a0)? };
                    with_view(o, |v| match name {
                        "setText" => v.text = s,
                        "append" => v.text.push_str(&s),
                        _ => v.hint = s,
                    });
                    changed(vm);
                    Val::NULL
                }
                "getText" | "getHint" => {
                    let s = with_view(o, |v| if name == "getText" { v.text.clone() } else { v.hint.clone() }).unwrap_or_default();
                    vm.jstring(s)
                }
                "length" => Val::int(with_view(o, |v| crate::text::len(&v.text) as i32).unwrap_or(0)),
                "setTextSize" => {
                    let size = args.last().map(|v| v.f()).unwrap_or(14.0);
                    with_view(o, |v| v.text_size = size);
                    changed(vm);
                    Val::NULL
                }
                "setTextColor" | "setBackgroundColor" => {
                    let c = a0.i() as u32;
                    with_view(o, |v| {
                        if name == "setTextColor" {
                            v.text_color = Some(c)
                        } else {
                            v.bg = Some(c)
                        }
                    });
                    changed(vm);
                    Val::NULL
                }
                "setTypeface" => {
                    // setTypeface(null, Typeface.BOLD) and friends.
                    let bold = args.get(1).is_some_and(|s| s.i() & 1 == 1);
                    with_view(o, |v| v.bold = bold);
                    changed(vm);
                    Val::NULL
                }
                "setGravity" => {
                    with_view(o, |v| v.gravity = a0.i());
                    changed(vm);
                    Val::NULL
                }
                "setPadding" | "setPaddingRelative" => {
                    let p = [a0.i(), args[1].i(), args[2].i(), args[3].i()];
                    with_view(o, |v| v.padding = p);
                    changed(vm);
                    Val::NULL
                }
                "setId" => {
                    with_view(o, |v| v.id = a0.i());
                    Val::NULL
                }
                "getId" => Val::int(with_view(o, |v| v.id).unwrap_or(-1)),
                "setTag" => {
                    with_view(o, |v| v.tag = a0.clone());
                    Val::NULL
                }
                "getTag" => with_view(o, |v| v.tag.clone()).unwrap_or(Val::NULL),
                "setOnClickListener" => {
                    with_view(o, |v| v.on_click = a0.clone());
                    Val::NULL
                }
                "setOnCheckedChangeListener" => {
                    with_view(o, |v| v.on_checked = a0.clone());
                    Val::NULL
                }
                "setVisibility" => {
                    with_view(o, |v| v.visibility = a0.i());
                    changed(vm);
                    Val::NULL
                }
                "getVisibility" => Val::int(with_view(o, |v| v.visibility).unwrap_or(0)),
                "setEnabled" => {
                    with_view(o, |v| v.enabled = a0.z());
                    changed(vm);
                    Val::NULL
                }
                "isEnabled" => Val::bool(with_view(o, |v| v.enabled).unwrap_or(true)),
                "setChecked" => {
                    let was = with_view(o, |v| core::mem::replace(&mut v.checked, a0.z())).unwrap_or(false);
                    changed(vm);
                    if was != a0.z() {
                        notify_checked(vm, o)?;
                    }
                    Val::NULL
                }
                "isChecked" => Val::bool(with_view(o, |v| v.checked).unwrap_or(false)),
                "toggle" => {
                    with_view(o, |v| v.checked = !v.checked);
                    changed(vm);
                    notify_checked(vm, o)?;
                    Val::NULL
                }
                "setProgress" | "setMax" => {
                    with_view(o, |v| {
                        if name == "setMax" {
                            v.max = a0.i().max(1)
                        } else {
                            v.progress = a0.i()
                        }
                    });
                    changed(vm);
                    Val::NULL
                }
                "getProgress" => Val::int(with_view(o, |v| v.progress).unwrap_or(0)),
                "getMax" => Val::int(with_view(o, |v| v.max).unwrap_or(100)),
                "setOrientation" => {
                    with_view(o, |v| v.vertical = a0.i() == 1);
                    changed(vm);
                    Val::NULL
                }
                "getOrientation" => Val::int(with_view(o, |v| v.vertical as i32).unwrap_or(0)),
                "addView" => {
                    let Val::R(child) = &a0 else { return vm.npe("addView(null)") };
                    let at = if sig.starts_with("(Landroid/view/View;I") { Some(args[1].i()) } else { None };
                    with_view(o, |v| match at {
                        Some(i) if i >= 0 && (i as usize) <= v.children.len() => v.children.insert(i as usize, child.clone()),
                        _ => v.children.push(child.clone()),
                    });
                    changed(vm);
                    Val::NULL
                }
                "removeView" => {
                    with_view(o, |v| v.children.retain(|c| !matches!(&a0, Val::R(x) if Rc::ptr_eq(x, c))));
                    changed(vm);
                    Val::NULL
                }
                "removeViewAt" => {
                    with_view(o, |v| {
                        if (a0.i() as usize) < v.children.len() {
                            v.children.remove(a0.i() as usize);
                        }
                    });
                    changed(vm);
                    Val::NULL
                }
                "removeAllViews" => {
                    with_view(o, |v| v.children.clear());
                    changed(vm);
                    Val::NULL
                }
                "getChildCount" => Val::int(with_view(o, |v| v.children.len() as i32).unwrap_or(0)),
                "getChildAt" => with_view(o, |v| v.children.get(a0.i().max(0) as usize).cloned()).flatten().map(Val::R).unwrap_or(Val::NULL),
                "findViewById" => find(o, a0.i()).map(Val::R).unwrap_or(Val::NULL),
                "performClick" | "callOnClick" => {
                    vm.click(o)?;
                    Val::bool(true)
                }
                "getContext" | "getRootView" => vm.ui.activity.clone().map(Val::R).unwrap_or(Val::NULL),
                "post" | "postDelayed" => {
                    let delay = if name == "postDelayed" { args[1].j().max(0) as u64 } else { 0 };
                    vm.ui.timers.push(Timer { due: now + delay, run: a0 });
                    Val::bool(true)
                }
                "removeCallbacks" => {
                    vm.ui.timers.retain(|t| !t.run.same(&a0));
                    Val::bool(true)
                }
                "invalidate" | "requestLayout" | "requestFocus" | "clearFocus" => {
                    changed(vm);
                    if name == "requestFocus" {
                        Val::bool(true)
                    } else {
                        Val::NULL
                    }
                }
                "setLayoutParams" | "setAlpha" | "setElevation" | "setMinimumHeight" | "setMinimumWidth" | "setAllCaps" | "setInputType" | "setSingleLine"
                | "setLines" | "setMaxLines" | "setError" | "setImageResource" | "setImageDrawable" | "setImageBitmap" | "setScaleType" | "setOnLongClickListener"
                | "setOnTouchListener" | "setFocusable" | "setClickable" | "setSelection" | "setBackground" | "setBackgroundResource" | "addTextChangedListener"
                | "setIndeterminate" | "setOnSeekBarChangeListener" | "setTextAlignment" | "setLetterSpacing" | "setMinWidth" | "setMinHeight" => Val::NULL,
                "getWidth" | "getHeight" | "getMeasuredWidth" | "getMeasuredHeight" => Val::int(0),
                _ => return Ok(None),
            }
        }
        2 => match name {
            "setContentView" => {
                let v = match &a0 {
                    Val::R(v) => v.clone(),
                    _ if sig.starts_with("(I") => vm.inflate(a0.i())?,
                    _ => return vm.npe("setContentView(null)"),
                };
                vm.ui.content = Some(v);
                vm.ui.dirty = true;
                Val::NULL
            }
            "setTitle" => {
                let t = if sig == "(I)V" { vm.res_string(a0.i())? } else { vm.to_jstring(&a0)? };
                vm.ui.title = Some(t);
                vm.ui.dirty = true;
                Val::NULL
            }
            "getTitle" => {
                let t = vm.ui.title.clone().unwrap_or_default();
                vm.jstring(t)
            }
            "findViewById" => match vm.ui.content.clone() {
                Some(root) => find(&root, a0.i()).map(Val::R).unwrap_or(Val::NULL),
                None => Val::NULL,
            },
            "finish" | "finishAffinity" => {
                vm.ui.finished = true;
                Val::NULL
            }
            "isFinishing" => Val::bool(vm.ui.finished),
            "onBackPressed" => {
                vm.ui.finished = true;
                Val::NULL
            }
            "runOnUiThread" => {
                vm.call_virtual(&a0, "run", "()V", Vec::new())?;
                Val::NULL
            }
            "getApplicationContext" | "getBaseContext" | "getApplication" => this,
            "getPackageName" => vm.jstring("justos.app".into()),
            "getSystemService" | "getIntent" | "getActionBar" | "getSupportActionBar" | "getWindow" | "getSharedPreferences" => Val::NULL,
            n if n.starts_with("on") => Val::NULL,
            _ => return Ok(None),
        },
        3 => match name {
            "show" => {
                let (text, long) = match &*o.borrow() {
                    Obj::Inst(i) => (
                        match &i.native {
                            Native::Toast(t) => t.clone(),
                            _ => String::new(),
                        },
                        i.fields.get("$long").is_some_and(|v| v.z()),
                    ),
                    _ => (String::new(), false),
                };
                vm.ui.toasts.push((text, if long { 3500 } else { 2000 }));
                vm.ui.dirty = true;
                Val::NULL
            }
            "setText" => {
                let s = vm.to_jstring(&a0)?;
                if let Obj::Inst(Inst { native: Native::Toast(t), .. }) = &mut *o.borrow_mut() {
                    *t = s;
                }
                Val::NULL
            }
            "cancel" | "setDuration" | "setGravity" => Val::NULL,
            _ => return Ok(None),
        },
        4 => match name {
            "post" | "postDelayed" | "postAtTime" => {
                let delay = match name {
                    "postDelayed" => args[1].j().max(0) as u64,
                    "postAtTime" => (args[1].j().max(0) as u64).saturating_sub(now),
                    _ => 0,
                };
                vm.ui.timers.push(Timer { due: now + delay, run: a0 });
                Val::bool(true)
            }
            "removeCallbacks" => {
                vm.ui.timers.retain(|t| !t.run.same(&a0));
                Val::NULL
            }
            "removeCallbacksAndMessages" => {
                vm.ui.timers.clear();
                Val::NULL
            }
            _ => return Ok(None),
        },
        _ => return Ok(None),
    }))
}

fn notify_checked(vm: &mut Vm, o: &Ref) -> JResult<()> {
    let (l, checked) = with_view(o, |v| (v.on_checked.clone(), v.checked)).unwrap_or((Val::NULL, false));
    if !l.is_null() {
        vm.call_virtual(&l, "onCheckedChanged", "(Landroid/widget/CompoundButton;Z)V", alloc::vec![Val::R(o.clone()), Val::bool(checked)])?;
    }
    Ok(())
}

impl Vm {
    /// The program's main screen: an `Activity` subclass (`MainActivity`
    /// if there is one).
    pub fn activity_class(&mut self) -> Option<Rc<str>> {
        let mut found = Vec::new();
        for name in self.class_names() {
            let Some(c) = self.class(&name) else { continue };
            if c.access & (crate::dex::ACC_ABSTRACT | crate::dex::ACC_INTERFACE) != 0 {
                continue;
            }
            if name.as_ref() != ACTIVITY && self.is_subclass(&name, ACTIVITY) {
                found.push(name);
            }
        }
        let main = found.iter().find(|n| java_name(n).rsplit('.').next() == Some("MainActivity")).cloned();
        main.or_else(|| found.first().cloned())
    }

    /// Creates the activity and runs `onCreate`, `onStart` and `onResume`.
    pub fn start_activity(&mut self, class: &str) -> JResult<Ref> {
        let a = self.construct(class, "()V", Vec::new())?;
        self.ui.activity = Some(a.clone());
        let this = Val::R(a.clone());
        self.call_virtual(&this, "onCreate", "(Landroid/os/Bundle;)V", alloc::vec![Val::NULL])?;
        self.call_virtual(&this, "onStart", "()V", Vec::new())?;
        self.call_virtual(&this, "onResume", "()V", Vec::new())?;
        self.ui.dirty = true;
        Ok(a)
    }

    /// The window is closing: `onPause`, `onStop`, `onDestroy`.
    pub fn stop_activity(&mut self) -> JResult<()> {
        if let Some(a) = self.ui.activity.clone() {
            let this = Val::R(a);
            for m in ["onPause", "onStop", "onDestroy"] {
                self.call_virtual(&this, m, "()V", Vec::new())?;
            }
        }
        Ok(())
    }

    /// The back button.
    pub fn back(&mut self) -> JResult<()> {
        if let Some(a) = self.ui.activity.clone() {
            self.call_virtual(&Val::R(a), "onBackPressed", "()V", Vec::new())?;
        }
        Ok(())
    }

    /// The user clicked a view.
    pub fn click(&mut self, v: &Ref) -> JResult<()> {
        let (kind, listener, method) = match view(v) {
            Some(x) if x.enabled => (x.kind, x.on_click.clone(), x.on_click_method.clone()),
            _ => return Ok(()),
        };
        if kind == ViewKind::Check {
            with_view(v, |x| x.checked = !x.checked);
            self.ui.dirty = true;
            notify_checked(self, v)?;
        }
        if !listener.is_null() {
            self.call_virtual(&listener, "onClick", "(Landroid/view/View;)V", alloc::vec![Val::R(v.clone())])?;
        } else if let (Some(m), Some(a)) = (method, self.ui.activity.clone()) {
            // android:onClick="name": the activity's public name(View).
            self.call_virtual(&Val::R(a), &m, "(Landroid/view/View;)V", alloc::vec![Val::R(v.clone())])?;
        }
        self.ui.dirty = true;
        Ok(())
    }

    /// Typing into an `EditText`: `s` is added, or with `back` a character
    /// is taken away.
    pub fn type_text(&mut self, v: &Ref, s: &str, back: bool) {
        with_view(v, |x| {
            if back {
                x.text.pop();
            } else {
                x.text.push_str(s);
            }
        });
        self.ui.dirty = true;
    }

    /// Runs the `Handler` and `View.post` timers that are due.
    pub fn run_timers(&mut self) -> JResult<()> {
        let now = self.host.uptime_ms();
        let (due, rest): (Vec<Timer>, Vec<Timer>) = core::mem::take(&mut self.ui.timers).into_iter().partition(|t| t.due <= now);
        self.ui.timers = rest;
        for t in due {
            self.call_virtual(&t.run, "run", "()V", Vec::new())?;
            self.ui.dirty = true;
        }
        Ok(())
    }

    /// When the next timer is due (uptime in milliseconds).
    pub fn next_timer(&self) -> Option<u64> {
        self.ui.timers.iter().map(|t| t.due).min()
    }
}

const RESOURCES: &str = "Landroid/content/res/Resources;";
const INFLATER: &str = "Landroid/view/LayoutInflater;";

/// A plain library object (`Resources`, `LayoutInflater`).
fn plain(class: &str) -> Val {
    Val::R(new_ref(Obj::Inst(Inst { class: Rc::from(class), fields: BTreeMap::new(), native: Native::None })))
}

/// The text of a layout value: a literal or `@string/...`.
fn res_text(vm: &Vm, v: &Value) -> Option<String> {
    match vm.res.resolve(v) {
        Value::Str(s) => Some(s.clone()),
        Value::Int(i) => Some(format!("{i}")),
        Value::Float(f) | Value::Dim(f, _) => Some(format!("{f}")),
        Value::Bool(b) => Some(format!("{b}")),
        Value::Ref(id) => vm.res.string(*id),
        _ => None,
    }
}

fn res_color(vm: &Vm, v: &Value) -> Option<u32> {
    match vm.res.resolve(v) {
        Value::Color(c) => Some(*c),
        Value::Str(s) => parse_color(s),
        _ => None,
    }
}

fn res_num(vm: &Vm, v: &Value) -> Option<f32> {
    match vm.res.resolve(v) {
        Value::Dim(f, _) | Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f32),
        _ => None,
    }
}

/// The class a layout tag names: `TextView` is `android.widget.TextView`,
/// `view` takes its `class` attribute, a full name is the program's own.
fn tag_class(e: &Element) -> String {
    let tag = match (e.name.as_str(), e.attr("class")) {
        ("view", Some(Value::Str(c))) => c.as_str(),
        (t, _) => t,
    };
    if tag.contains('.') {
        return format!("L{};", tag.replace('.', "/"));
    }
    for pkg in ["android/widget/", "android/view/"] {
        let c = format!("L{pkg}{tag};");
        if kind_of(&c).is_some() {
            return c;
        }
    }
    format!("Landroid/widget/{tag};")
}

/// Creates the view of one element.
fn create(vm: &mut Vm, e: &Element) -> JResult<Option<Ref>> {
    let class = tag_class(e);
    let ctx = vm.ui.activity.clone().map(Val::R).unwrap_or(Val::NULL);
    let o = if vm.class(&class).is_some() {
        // The program's own view: its (Context, AttributeSet) constructor.
        let two = "(Landroid/content/Context;Landroid/util/AttributeSet;)V";
        if vm.find_method(&class, "<init>", two).is_some() {
            vm.construct(&class, two, alloc::vec![ctx, Val::NULL])?
        } else {
            vm.construct(&class, "(Landroid/content/Context;)V", alloc::vec![ctx])?
        }
    } else if kind_of(alias(&class).unwrap_or(&class)).is_some() {
        vm.new_object(&class)?
    } else {
        // A widget this library does not have: a box for its children.
        let stand_in = if e.children.is_empty() { "Landroid/view/View;" } else { "Landroid/widget/FrameLayout;" };
        vm.new_object(stand_in)?
    };
    let is_view = view(&o).is_some();
    Ok(is_view.then_some(o))
}

/// The attributes of a layout element on its view.
fn apply(vm: &mut Vm, o: &Ref, e: &Element) {
    let mut tag = None;
    for (name, v) in &e.attrs {
        let name = name.as_str();
        let text = res_text(vm, v);
        let color = res_color(vm, v);
        let num = res_num(vm, v);
        let int = vm.res.resolve(v).int();
        let flag = matches!(vm.res.resolve(v), Value::Bool(true));
        with_view(o, |x| match name {
            "id" => {
                if let Value::Ref(id) = v {
                    x.id = *id as i32;
                }
            }
            "text" => x.text = text.unwrap_or_default(),
            "hint" => x.hint = text.unwrap_or_default(),
            "textSize" => x.text_size = num.unwrap_or(0.0),
            "textColor" => x.text_color = color.or(x.text_color),
            "background" => x.bg = color.or(x.bg),
            "textStyle" => x.bold = int.unwrap_or(0) & 1 == 1,
            "gravity" => x.gravity = int.unwrap_or(0),
            "orientation" => x.vertical = int == Some(1),
            "visibility" => x.visibility = [0, 4, 8].get(int.unwrap_or(0) as usize).copied().unwrap_or(0),
            "enabled" => x.enabled = flag,
            "checked" => x.checked = flag,
            "max" => x.max = int.unwrap_or(100),
            "progress" => x.progress = int.unwrap_or(0),
            "padding" => x.padding = [num.unwrap_or(0.0) as i32; 4],
            "paddingLeft" | "paddingStart" => x.padding[0] = num.unwrap_or(0.0) as i32,
            "paddingTop" => x.padding[1] = num.unwrap_or(0.0) as i32,
            "paddingRight" | "paddingEnd" => x.padding[2] = num.unwrap_or(0.0) as i32,
            "paddingBottom" => x.padding[3] = num.unwrap_or(0.0) as i32,
            "paddingHorizontal" => {
                x.padding[0] = num.unwrap_or(0.0) as i32;
                x.padding[2] = x.padding[0];
            }
            "paddingVertical" => {
                x.padding[1] = num.unwrap_or(0.0) as i32;
                x.padding[3] = x.padding[1];
            }
            "onClick" => x.on_click_method = text,
            "tag" => tag = text,
            _ => {}
        });
    }
    if let Some(t) = tag {
        let t = vm.jstring(t);
        with_view(o, |x| x.tag = t);
    }
}

/// The views of one element: one, or the children of a `<merge>`.
pub(crate) fn inflate_element(vm: &mut Vm, e: &Element, depth: usize) -> JResult<Vec<Ref>> {
    if depth > 64 {
        return vm.throw("Landroid/view/InflateException;", "layouts include each other");
    }
    match e.name.as_str() {
        "requestFocus" | "tag" | "fragment" => return Ok(Vec::new()),
        "include" => {
            let Some(Value::Ref(id)) = e.attr("layout").cloned() else { return Ok(Vec::new()) };
            let Some(inner) = vm.res.layout(id) else { return Ok(Vec::new()) };
            let views = inflate_element(vm, &inner, depth + 1)?;
            if let (Some(Value::Ref(new_id)), [v]) = (e.attr("id"), views.as_slice()) {
                with_view(v, |x| x.id = *new_id as i32);
            }
            if let (Some(Value::Int(vis)), [v]) = (e.attr("visibility"), views.as_slice()) {
                with_view(v, |x| x.visibility = [0, 4, 8].get(*vis as usize).copied().unwrap_or(0));
            }
            return Ok(views);
        }
        "merge" => {
            let mut out = Vec::new();
            for c in &e.children {
                out.extend(inflate_element(vm, c, depth + 1)?);
            }
            return Ok(out);
        }
        _ => {}
    }
    let Some(o) = create(vm, e)? else { return Ok(Vec::new()) };
    apply(vm, &o, e);
    for c in &e.children {
        let kids = inflate_element(vm, c, depth + 1)?;
        with_view(&o, |x| x.children.extend(kids));
    }
    Ok(alloc::vec![o])
}

impl Vm {
    /// The views of layout `id` (`R.layout.x`).
    pub fn inflate(&mut self, id: i32) -> JResult<Ref> {
        let Some(root) = self.res.layout(id as u32) else {
            return self.throw("Landroid/content/res/Resources$NotFoundException;", &format!("Resource ID #0x{:x}", id as u32));
        };
        let mut views = inflate_element(self, &root, 0)?;
        if views.len() == 1 {
            return Ok(views.remove(0));
        }
        // A <merge> without a parent: a vertical box.
        let o = self.new_object("Landroid/widget/FrameLayout;")?;
        with_view(&o, |x| x.children = views);
        Ok(o)
    }

    /// `getString(id)`, as Android throws for a missing one.
    fn res_string(&mut self, id: i32) -> JResult<String> {
        match self.res.string(id as u32) {
            Some(s) => Ok(s),
            None => self.throw("Landroid/content/res/Resources$NotFoundException;", &format!("String resource ID #0x{:x}", id as u32)),
        }
    }

    /// `getString(id, args...)`: the string formatted as `String.format`.
    fn res_format(&mut self, args: &[Val]) -> JResult<Val> {
        let s = self.res_string(args[0].i())?;
        let s = match args.get(1) {
            Some(a) => self.format_args(&s, a)?,
            None => s,
        };
        Ok(self.jstring(s))
    }

    fn not_found<T>(&mut self, id: i32) -> JResult<T> {
        self.throw("Landroid/content/res/Resources$NotFoundException;", &format!("Resource ID #0x{:x}", id as u32))
    }
}

/// `inflate(id, parent, attach)` of `LayoutInflater` and `View.inflate`.
fn inflate_into(vm: &mut Vm, id: i32, parent: &Val, attach: bool) -> JResult<Val> {
    let v = vm.inflate(id)?;
    match parent {
        Val::R(p) if attach => {
            with_view(p, |x| x.children.push(v));
            vm.ui.dirty = true;
            Ok(parent.clone())
        }
        _ => Ok(Val::R(v)),
    }
}

/// The methods of `Resources`, of `LayoutInflater` and the resource
/// methods of `Context`.
fn res_method(vm: &mut Vm, class: &str, name: &str, sig: &str, args: &[Val]) -> JResult<Option<Val>> {
    let id = args.first().map(|a| a.i()).unwrap_or(0);
    if class == INFLATER {
        return Ok(match name {
            "inflate" => {
                let parent = args.get(1).cloned().unwrap_or(Val::NULL);
                let attach = args.get(2).map(|a| a.z()).unwrap_or(!parent.is_null());
                Some(inflate_into(vm, id, &parent, attach)?)
            }
            "cloneInContext" => Some(plain(INFLATER)),
            _ => None,
        });
    }
    let is_res = class == RESOURCES;
    Ok(Some(match name {
        "getString" if sig.starts_with("(I") => vm.res_format(args)?,
        "getText" if sig.starts_with("(I") => {
            let s = vm.res_string(id)?;
            vm.jstring(s)
        }
        "getQuantityString" if is_res => {
            let s = vm.res_string(id)?;
            let s = match args.get(2) {
                Some(a) => vm.format_args(&s, a)?,
                None => s,
            };
            vm.jstring(s)
        }
        "getColor" => match vm.res.get(id as u32).and_then(|v| v.int()) {
            Some(c) => Val::int(c),
            None => return vm.not_found(id),
        },
        "getInteger" | "getBoolean" if is_res => match vm.res.get(id as u32).and_then(|v| v.int()) {
            Some(i) if name == "getBoolean" => Val::bool(i != 0),
            Some(i) => Val::int(i),
            None => return vm.not_found(id),
        },
        "getDimension" | "getDimensionPixelSize" | "getDimensionPixelOffset" if is_res => match vm.res.get(id as u32).cloned().as_ref().and_then(|v| res_num(vm, v)) {
            Some(f) if name == "getDimension" => Val::float(f),
            Some(f) => Val::int(f as i32),
            None => return vm.not_found(id),
        },
        "getStringArray" | "getTextArray" | "getIntArray" if is_res => {
            let Some(items) = vm.res.array(id as u32) else { return vm.not_found(id) };
            if name == "getIntArray" {
                let data = items.iter().map(|v| Val::int(v.int().unwrap_or(0))).collect();
                Vm::new_array_of("[I", data)
            } else {
                let mut data = Vec::new();
                for v in &items {
                    let s = res_text(vm, v).unwrap_or_default();
                    data.push(vm.jstring(s));
                }
                Vm::new_array_of("[Ljava/lang/String;", data)
            }
        }
        "getIdentifier" if is_res => {
            let n = Vm::str_of(&args[0]).unwrap_or_default();
            let kind = args.get(1).and_then(Vm::str_of).unwrap_or_default();
            // "type/name" or "package:type/name" in the name alone.
            let n = String::from(n.rsplit(':').next().unwrap_or(""));
            let (kind, n) = match n.split_once('/') {
                Some((k, n)) => (String::from(k), String::from(n)),
                None => (kind, n),
            };
            Val::int(vm.res.id(&kind, &n).unwrap_or(0) as i32)
        }
        "getResourceEntryName" | "getResourceTypeName" | "getResourceName" if is_res => {
            let Some((kind, n)) = vm.res.name(id as u32) else { return vm.not_found(id) };
            let s = match name {
                "getResourceEntryName" => String::from(n),
                "getResourceTypeName" => String::from(kind),
                _ => format!("justos.app:{kind}/{n}"),
            };
            vm.jstring(s)
        }
        "getResources" => plain(RESOURCES),
        "getLayoutInflater" => plain(INFLATER),
        "getDrawable" | "getColorStateList" | "getDisplayMetrics" | "getConfiguration" | "getTheme" if is_res || name == "getDrawable" => Val::NULL,
        _ => return Ok(None),
    }))
}
