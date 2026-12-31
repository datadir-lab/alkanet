// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Text in many scripts, each with an empty field to type the same with the keyboard of the phone.

use rune::tok::{self, Theme, type_};
use rune::{AppSpec, Cx, El, ScrollSpec, TextEdit, WindowSpec, col, el, row, text, text_input};

/// Key, language, and a sentence that uses its letters. Arabic and Hebrew run from right to left.
pub const SAMPLES: [(&str, &str, &str); 12] = [
    (
        "english",
        "English",
        "The quick brown fox jumps over the lazy dog.",
    ),
    (
        "slovak",
        "Slovenčina",
        "Kŕdeľ šťastných ďatľov učí pri ústí Váhu mĺkveho koňa obhrýzať kôru.",
    ),
    (
        "german",
        "Deutsch",
        "Zwölf Boxkämpfer jagen Viktor quer über den großen Sylter Deich.",
    ),
    (
        "russian",
        "Русский",
        "Съешь же ещё этих мягких французских булок, да выпей чаю.",
    ),
    (
        "arabic",
        "العربية",
        "نص حكيم له سر قاطع وذو شأن عظيم مكتوب على ثوب أخضر.",
    ),
    ("hebrew", "עברית", "דג סקרן שט בים מאוכזב ולפתע מצא חברה."),
    (
        "hindi",
        "हिन्दी",
        "ऋषियों को सताने वाले दुष्ट राक्षसों का राजा रावण था।",
    ),
    (
        "japanese",
        "日本語",
        "いろはにほへと ちりぬるを わかよたれそ つねならむ",
    ),
    (
        "chinese",
        "中文",
        "天地玄黄，宇宙洪荒。日月盈昃，辰宿列张。",
    ),
    (
        "korean",
        "한국어",
        "키스의 고유조건은 입술끼리 만나야 하고 특별한 기술은 필요치 않다.",
    ),
    (
        "thai",
        "ไทย",
        "เป็นมนุษย์สุดประเสริฐเลิศคุณค่า กว่าบรรดาฝูงสัตว์เดรัจฉาน",
    ),
    ("emoji", "Emoji", "👋🏻 👋🏽 👋🏿 👩🏾‍💻 🇸🇰 🇩🇪 🇯🇵 🏳️‍🌈"),
];

/// One empty field for each sample.
pub struct Samples {
    pub fields: Vec<TextEdit>,
}

impl Default for Samples {
    fn default() -> Self {
        let fields = SAMPLES.iter().map(|_| TextEdit::new("")).collect();
        Self { fields }
    }
}

/// Puts the chat screens on top. Back on the phone returns here. Does nothing if they are open.
pub fn open_chats() {
    let spec = AppSpec::without_init("Chats", crate::SIZE, alkanet_messaging_ui::view);
    let _ = rune::open_window(WindowSpec::from_app(
        "chats",
        spec.with_state(crate::chats()),
    ));
}

/// The samples, and a button that opens the chats again.
pub fn view(samples: &Samples, cx: &mut Cx<Samples>) -> El {
    let theme = tok::theme(cx.system_dark());
    let [top, right, bottom, left] = cx.safe_area();
    let bottom = bottom.max(cx.keyboard_inset());
    let mut list = col().key("samples").w_full().gap(16.0);
    for (index, sample) in SAMPLES.iter().enumerate() {
        let field = samples.fields.get(index).cloned().unwrap_or_default();
        list = list.child(sample_view(index, *sample, &field, &theme));
    }
    col()
        .w_full()
        .h_full()
        .fill(theme.bg)
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .child(header(&theme))
        .child(
            list.padding(16.0)
                .scroll(ScrollSpec::default())
                .grow(1.0)
                .min_h(0.0),
        )
}

fn header(theme: &Theme) -> El {
    let open = el()
        .key("open-chats")
        .role("button")
        .label("Open the chats")
        .focusable(true)
        .px(14.0)
        .py(10.0)
        .radius(10.0)
        .fill(theme.card)
        .on_press(|_: &mut Samples| open_chats())
        .child(text("Chats").font(type_::BODY).color(theme.text));
    row()
        .w_full()
        .padding(16.0)
        .gap(12.0)
        .center_y()
        .child(
            text("Text samples")
                .font(type_::TITLE)
                .color(theme.text)
                .grow(1.0),
        )
        .child(open)
}

fn sample_view(index: usize, sample: (&str, &str, &str), field: &TextEdit, theme: &Theme) -> El {
    let (key, language, sentence) = sample;
    let input = text_input(field, type_::BODY)
        .key(format!("field-{key}"))
        .label(format!("Type the {language} sample"))
        .color(theme.text)
        .w_full()
        .h(44.0)
        .padding(12.0)
        .radius(10.0)
        .fill(theme.card)
        .on_edit_opt(move |samples: &mut Samples| samples.fields.get_mut(index));
    col()
        .key(format!("sample-{key}"))
        .w_full()
        .gap(6.0)
        .child(
            text(language)
                .font(type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(
            text(sentence)
                .font(type_::BODY)
                .color(theme.text)
                .key(format!("text-{key}")),
        )
        .child(input)
}
