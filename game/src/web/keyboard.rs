//! Physical KeyboardEvent.code values and the names used by saved bindings.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

macro_rules! keys {
    ($($id:ident : $code:literal => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Scancode { $($id),+ }
        impl Scancode {
            pub fn from_code(code: &str) -> Option<Self> {
                match code { $($code => Some(Self::$id),)+ _ => None }
            }
            pub fn from_name(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$id),)+ _ => None }
            }
            pub fn name(self) -> &'static str {
                match self { $(Self::$id => $name,)+ }
            }
        }
    };
}
keys! {
    A:"KeyA"=>"A", B:"KeyB"=>"B", C:"KeyC"=>"C", D:"KeyD"=>"D",
    E:"KeyE"=>"E", F:"KeyF"=>"F", G:"KeyG"=>"G", H:"KeyH"=>"H",
    I:"KeyI"=>"I", J:"KeyJ"=>"J", K:"KeyK"=>"K", L:"KeyL"=>"L",
    M:"KeyM"=>"M", N:"KeyN"=>"N", O:"KeyO"=>"O", P:"KeyP"=>"P",
    Q:"KeyQ"=>"Q", R:"KeyR"=>"R", S:"KeyS"=>"S", T:"KeyT"=>"T",
    U:"KeyU"=>"U", V:"KeyV"=>"V", W:"KeyW"=>"W", X:"KeyX"=>"X",
    Y:"KeyY"=>"Y", Z:"KeyZ"=>"Z",
    Num0:"Digit0"=>"0", Num1:"Digit1"=>"1", Num2:"Digit2"=>"2",
    Num3:"Digit3"=>"3", Num4:"Digit4"=>"4", Num5:"Digit5"=>"5",
    Num6:"Digit6"=>"6", Num7:"Digit7"=>"7", Num8:"Digit8"=>"8",
    Num9:"Digit9"=>"9",
    Space:"Space"=>"Space", Escape:"Escape"=>"Escape", Tab:"Tab"=>"Tab",
    Return:"Enter"=>"Return", KpEnter:"NumpadEnter"=>"Keypad Enter",
    Left:"ArrowLeft"=>"Left", Right:"ArrowRight"=>"Right",
    Up:"ArrowUp"=>"Up", Down:"ArrowDown"=>"Down",
    LShift:"ShiftLeft"=>"Left Shift", RShift:"ShiftRight"=>"Right Shift",
    LCtrl:"ControlLeft"=>"Left Ctrl", RCtrl:"ControlRight"=>"Right Ctrl",
    LAlt:"AltLeft"=>"Left Alt", RAlt:"AltRight"=>"Right Alt",
    Backspace:"Backspace"=>"Backspace", Delete:"Delete"=>"Delete",
    Minus:"Minus"=>"-", Equals:"Equal"=>"=", Slash:"Slash"=>"/",
    Comma:"Comma"=>",", Period:"Period"=>".", Semicolon:"Semicolon"=>";",
    F11:"F11"=>"F11",
}
