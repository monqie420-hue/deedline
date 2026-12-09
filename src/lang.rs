use crate::models::{Intent, Lang};

pub fn detect(text: &str) -> Lang {
    for c in text.chars() {
        let u = c as u32;
        if (0x0600..=0x06FF).contains(&u) {
            return Lang::Ar;
        }
        if (0x0400..=0x04FF).contains(&u) {
            return Lang::Ru;
        }
    }
    Lang::En
}

pub fn greeting(l: Lang, business: &str, agent: &str) -> String {
    match l {
        Lang::En => format!(
            "Hi! 👋 Thanks for messaging {business}. I'm {agent}'s assistant — I can share matching options and book a viewing right away. Are you looking to buy or rent?"
        ),
        Lang::Ru => format!(
            "Здравствуйте! 👋 Спасибо, что написали в {business}. Я ассистент агента {agent} — подберу варианты и сразу запишу вас на просмотр. Вы хотите купить или арендовать?"
        ),
        Lang::Ar => format!(
            "أهلاً! 👋 شكراً لتواصلك مع {business}. أنا مساعد الوكيل {agent} — أستطيع اقتراح خيارات مناسبة وحجز معاينة فوراً. هل تبحث للشراء أم للإيجار؟"
        ),
    }
}

pub fn ask_intent(l: Lang) -> String {
    match l {
        Lang::En => "Are you looking to buy or rent?".to_string(),
        Lang::Ru => "Вы хотите купить или арендовать?".to_string(),
        Lang::Ar => "هل تبحث للشراء أم للإيجار؟".to_string(),
    }
}

pub fn ask_budget(l: Lang, intent: Option<Intent>) -> String {
    match (l, intent) {
        (Lang::En, Some(Intent::Rent)) => "Great. What's your monthly rent budget (in AED)?".to_string(),
        (Lang::En, _) => "Great. What budget range are you working with (in AED)?".to_string(),
        (Lang::Ru, Some(Intent::Rent)) => "Отлично. Какой бюджет аренды в месяц (в дирхамах)?".to_string(),
        (Lang::Ru, _) => "Отлично. Какой у вас бюджет (в дирхамах)?".to_string(),
        (Lang::Ar, Some(Intent::Rent)) => "ممتاز. ما ميزانيتك الشهرية للإيجار (بالدرهم)؟".to_string(),
        (Lang::Ar, _) => "ممتاز. ما ميزانيتك (بالدرهم)؟".to_string(),
    }
}

pub fn ask_area(l: Lang) -> String {
    match l {
        Lang::En => "Which areas are you considering? (e.g. Dubai Marina, JVC, Downtown)".to_string(),
        Lang::Ru => "Какие районы рассматриваете? (например, Dubai Marina, JVC, Downtown)".to_string(),
        Lang::Ar => "ما المناطق التي تفضلها؟ (مثلاً دبي مارينا، JVC، داون تاون)".to_string(),
    }
}

pub fn ask_timeline(l: Lang) -> String {
    match l {
        Lang::En => "And what's your timeline — moving in the next few months, or just exploring?".to_string(),
        Lang::Ru => "И на какие сроки — планируете сделку в ближайшие месяцы или пока смотрите?".to_string(),
        Lang::Ar => "وما هو الموعد المتوقع للشراء أو الاستئجار؟".to_string(),
    }
}

pub fn ask_financing(l: Lang) -> String {
    match l {
        Lang::En => "Last one: will you be paying cash or using a mortgage?".to_string(),
        Lang::Ru => "Последний вопрос: оплата наличными или ипотека?".to_string(),
        Lang::Ar => "سؤال أخير: الدفع نقداً أم عبر تمويل عقاري؟".to_string(),
    }
}

pub fn ask_name(l: Lang, agent: &str) -> String {
    match l {
        Lang::En => format!("May I have your name so {agent} knows who to ask for?"),
        Lang::Ru => format!("Как вас зовут, чтобы {agent} знал, кто вас ждёт?"),
        Lang::Ar => format!("ما اسمك حتى يعرف {agent} من يقابله؟"),
    }
}

pub fn offer_slots(l: Lang, name: &str, agent: &str) -> String {
    match l {
        Lang::En => format!(
            "Perfect, {name}. {agent} can show you options today at 6:00 PM or tomorrow at 11:00 AM — which works better?"
        ),
        Lang::Ru => format!(
            "Отлично, {name}. {agent} может показать варианты сегодня в 18:00 или завтра в 11:00 — что удобнее?"
        ),
        Lang::Ar => format!(
            "رائع يا {name}. يستطيع {agent} عرض الخيارات اليوم الساعة 6 مساءً أو غداً الساعة 11 صباحاً — أيهما أنسب؟"
        ),
    }
}

pub fn confirm(l: Lang, agent: &str, slot: &str) -> String {
    match l {
        Lang::En => format!(
            "Done! {agent} will meet you {slot} and will call you in a few minutes to confirm. Anything else I can help with meanwhile?"
        ),
        Lang::Ru => format!(
            "Готово! {agent} встретит вас {slot} и через пару минут позвонит для подтверждения."
        ),
        Lang::Ar => format!(
            "تم! سيقابلك {agent} في {slot} وسيتصل بك خلال دقائق للتأكيد."
        ),
    }
}

pub fn slot_display(l: Lang, slot: &str) -> String {
    if slot.starts_with("today") {
        match l {
            Lang::En => "today at 6:00 PM".to_string(),
            Lang::Ru => "сегодня в 18:00".to_string(),
            Lang::Ar => "اليوم الساعة 6 مساءً".to_string(),
        }
    } else {
        match l {
            Lang::En => "tomorrow at 11:00 AM".to_string(),
            Lang::Ru => "завтра в 11:00".to_string(),
            Lang::Ar => "غداً الساعة 11 صباحاً".to_string(),
        }
    }
}

pub fn nurture(l: Lang, agent: &str) -> String {
    match l {
        Lang::En => format!(
            "No problem at all — there's no rush. I'll send you matching options as they come up, and {agent} is here whenever you're ready."
        ),
        Lang::Ru => format!(
            "Без проблем — спешить некуда. Буду присылать подходящие варианты, а {agent} на связи, когда будете готовы."
        ),
        Lang::Ar => format!(
            "لا مشكلة إطلاقاً — لا داعي للعجلة. سأرسل لك الخيارات المناسبة عند توفرها، و{agent} جاهز عندما تكون مستعداً."
        ),
    }
}

pub fn nurture_more(l: Lang, agent: &str) -> String {
    match l {
        Lang::En => format!("Got it — {agent} will send you matching options shortly. Anything specific you'd like details on?"),
        Lang::Ru => format!("Понял — {agent} пришлёт подходящие варианты в ближайшее время. Подсказать что-то конкретное?"),
        Lang::Ar => format!("حسناً — سيرسل لك {agent} الخيارات المناسبة قريباً. هل تريد تفاصيل عن شيء محدد؟"),
    }
}

pub fn reprompt(l: Lang) -> String {
    match l {
        Lang::En => "Sorry, I didn't quite catch that — ",
        Lang::Ru => "Извините, не совсем понял — ",
        Lang::Ar => "عذراً، لم أفهم تماماً — ",
    }
    .to_string()
}

pub fn escalated(l: Lang, agent: &str) -> String {
    match l {
        Lang::En => format!("Of course — connecting you with {agent} now. They'll reply here shortly."),
        Lang::Ru => format!("Конечно — сейчас соединю вас с {agent}. Он ответит здесь совсем скоро."),
        Lang::Ar => format!("بكل تأكيد — سأوصلك الآن مع {agent} وسيرد عليك هنا قريباً."),
    }
}

pub fn relayed(l: Lang, agent: &str) -> String {
    match l {
        Lang::En => format!("{agent} has been notified and will reply here shortly."),
        Lang::Ru => format!("{agent} уведомлён и ответит здесь в ближайшее время."),
        Lang::Ar => format!("تم إشعار {agent} وسيرد عليك هنا قريباً."),
    }
}
