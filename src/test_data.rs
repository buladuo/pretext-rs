#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSample {
    pub label: &'static str,
    pub text: &'static str,
}

pub const TEXTS: &[TextSample] = &[
    TextSample {
        label: "Latin update",
        text: "Just tried the new update and it's so much better. The performance improvements are really noticeable, especially on older devices.",
    },
    TextSample {
        label: "Latin compatibility",
        text: "Does anyone know if this works with the latest version? I've been having some issues since the upgrade.",
    },
    TextSample {
        label: "Latin short",
        text: "This is exactly what I was looking for. Simple, clean, and does exactly what it says on the tin.",
    },
    TextSample {
        label: "Latin caching",
        text: "The key insight is that you can cache word measurements separately from layout results. This gives you the best of both worlds.",
    },
    TextSample {
        label: "Latin punctuation",
        text: "Performance is critical for this kind of library. If you can't measure hundreds of text blocks per frame, it's not useful for real applications.",
    },
    TextSample {
        label: "Latin hyphenation",
        text: "One thing I noticed is that the line breaking algorithm doesn't handle hyphenation. Is that on the roadmap?",
    },
    TextSample {
        label: "Arabic",
        text: "هذا النص باللغة العربية لاختبار دعم الاتجاه من اليمين إلى اليسار في مكتبة تخطيط النص",
    },
    TextSample {
        label: "Arabic short",
        text: "مرحبا بالعالم، هذه تجربة لقياس النص العربي وكسر الأسطر بشكل صحيح",
    },
    TextSample {
        label: "Hebrew",
        text: "זהו טקסט בעברית כדי לבדוק תמיכה בכיוון מימין לשמאל בספריית פריסת הטקסט",
    },
    TextSample {
        label: "Hebrew short",
        text: "שלום עולם, זוהי בדיקה למדידת טקסט עברי ושבירת שורות",
    },
    TextSample {
        label: "Mixed en+ar",
        text: "The meeting is scheduled for يوم الثلاثاء at the main office. Please bring your مستندات with you.",
    },
    TextSample {
        label: "Mixed report",
        text: "According to the report by محمد الأحمد, the results show significant improvement in performance.",
    },
    TextSample {
        label: "Mixed en+he",
        text: "The project name is פרויקט חדש and it was started last month by the research team.",
    },
    TextSample {
        label: "Mixed version",
        text: "Version 3.2.1 של התוכנה was released on January 15th with many improvements.",
    },
    TextSample {
        label: "Chinese",
        text: "这是一段中文文本，用于测试文本布局库对中日韩字符的支持。每个字符之间都可以断行。",
    },
    TextSample {
        label: "Chinese short",
        text: "性能测试显示，新的文本测量方法比传统方法快了将近一千五百倍。",
    },
    TextSample {
        label: "Japanese",
        text: "これはテキストレイアウトライブラリのテストです。日本語のテキストを正しく処理できるか確認します。",
    },
    TextSample {
        label: "Japanese short",
        text: "パフォーマンスは非常に重要です。フレームごとに数百のテキストブロックを測定する必要があります。",
    },
    TextSample {
        label: "Korean",
        text: "이것은 텍스트 레이아웃 라이브러리의 테스트입니다. 한국어 텍스트를 올바르게 처리할 수 있는지 확인합니다.",
    },
    TextSample {
        label: "Thai",
        text: "นี่คือข้อความทดสอบสำหรับไลบรารีจัดวางข้อความ ทดสอบการตัดคำภาษาไทย",
    },
    TextSample {
        label: "Emoji mixed",
        text: "The quick 🦊 jumped over the lazy 🐕 and then went home 🏠 to rest 😴 for the night.",
    },
    TextSample {
        label: "Emoji dense",
        text: "Great work! 👏👏👏 This is exactly what we needed 🎯 for the project 🚀",
    },
    TextSample {
        label: "Multi-script",
        text: "Hello مرحبا שלום 你好 こんにちは 안녕하세요 สวัสดี — a greeting in seven scripts!",
    },
    TextSample {
        label: "Numbers+RTL",
        text: "The price is $42.99 (approximately ٤٢٫٩٩ ريال or ₪158.50) including tax.",
    },
    TextSample {
        label: "Empty",
        text: "",
    },
    TextSample {
        label: "Single char",
        text: "A",
    },
    TextSample {
        label: "Whitespace",
        text: "   ",
    },
    TextSample {
        label: "Newlines",
        text: "Hello\nWorld\nMultiple\nLines",
    },
    TextSample {
        label: "Long word",
        text: "Superlongwordwithoutanyspacesthatshouldjustoverflowthelineandkeepgoing",
    },
    TextSample {
        label: "Long mixed",
        text: "In the heart of القاهرة القديمة, you can find ancient mosques alongside modern cafés. The city's history spans millennia. كل شارع يحكي قصة مختلفة about the rich cultural heritage.",
    },
];

pub const SIZES: &[u32] = &[12, 14, 15, 16, 18, 20, 24, 28];
pub const WIDTHS: &[u32] = &[150, 200, 250, 300, 350, 400, 500, 600];

#[cfg(test)]
mod tests {
    use super::{SIZES, TEXTS, WIDTHS};

    #[test]
    fn shared_test_data_is_non_empty() {
        assert!(!TEXTS.is_empty());
        assert!(!SIZES.is_empty());
        assert!(!WIDTHS.is_empty());
    }
}
