/// Zero-dependency, ultra-lightweight offline language detector.
/// Replaces the ~32 MB embedded dictionary models of `lingua` with instant
/// Unicode script classification + Latin diacritic & stopword scoring.
pub fn warm_up() {
    // No heavy model loading required; instant zero-overhead startup.
}

const TRADITIONAL_ONLY_CHARS: &str = "體國會學時為這發經來對們說機點東業車書語氣無開關電話問題讓與實際應該還進過從後見頭長間現處動當萬與專義樂習買亂爭亞產親僅優儲儀億價儉償儲兒黨蘭興養寫軍農決況凍準涼減幾憑凱擊劃劉則創刪別判利勁務動勵勸勻區醫華協單賣衛卻廠廳歷厲壓厭參雙變敘疊台號嘆鳴嘗嚴囑圍園圖團圓聖場塊堅報壓壞壘壯聲壺處備夠夢夥夾奪奮獎奧婦媽孫學寧實審寫寬寶將專尊尋對導壽層屬歲嶺島峽嶽川州巡帥師帳帶幫幣廣慶應龐廢庫廟廠廳開異棄張強彈歸錄彙總懸慶應懷態慘慢慣慮憂慶憲懂憶應戲戰戶房報擔據擠擦擬擴擾攝攤攔攜支敗敘數整敵斷無舊時書會來東樂機標樣檢檔欄權次歡歐歲歸殘殺毀畢氣漢湯溫準滿漢潔潛潤澤燈燒營獨獄獎獸獻環現電畫異當療發監盤盡眾睜瞞礎確礙禮社視禪離種稱積穩競筆築節範籌簽簡糧約紅紀納純紙級紛素索緊紫累細紹終組結絕絡給統絲經綜綠維綱網綿緊線練組細織終繪繳繼續羅罰罷罵美義習翹聯聰聲職聽肅脅脈腳脫臉臘臨舉興舊艙艦艱艷藝節範草藥處號虧衛補裝裏製複襲見觀覺覽親計訂訊討訓託記訛訝訟訣訪設許訴診註證評詞詢試詩話該詳語誤說請諸諾讀課誰調談誼謀謝謹識譜警譯議護譽變讓讚谷豐象豪豬貓貝貞負財貢貧貨販貪貫責貯貴買貸費貼貿賀資賈賊賑賓賜賞賠賢賣賤賦質賬賭賴賺賽贊贈贏趕起超趨足跡躍身車軌軍軒軟較載輔輕輛輝輩輪輯輸轉轍辦辭辯農迅迎近返還這進遠違連週進運過達違遙遜適遭遮遲遷選遺避還邁鄧郵鄰鄭鄉醫醬釀採釋里重野量金針釘釣鈴銀銅銘銜銷錄錢錦錫錯鍋鍵鍾鍛鎖鎮鏡長門閃閉開閒間閔悶閘鬧聞閥閣閱闊關闡隊階際陸陳陰陣險隨隱隸隻雄雅集雇雙雜雞離難雨雪雲零雷電需震霧露霸青靜非面韓音韻響頁頂頃項順須頑顧頓頒預領頗頸頻顆題額顏願類顧顯風飄飛食飢飯飲飼飽飾餅養餐餘館首香馬驅駐駕駿騎騙騷驟驗驚骨高髮鬥鬧鬱鬼魂魅魔魚魯鮮鳥鳳鳴鴨鴻鵝鷹鹿麥麵麻黃點黨鼠齊齒龍龜";

fn is_cjk_ideograph(c: char) -> bool {
    matches!(
        c as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF | 0x20000..=0x2A6DF
    )
}

fn is_kana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x309F | 0x30A0..=0x30FF | 0x31F0..=0x31FF)
}

fn is_hangul(c: char) -> bool {
    matches!(c as u32, 0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F)
}

fn is_cyrillic(c: char) -> bool {
    matches!(c as u32, 0x0400..=0x04FF | 0x0500..=0x052F)
}

fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F)
}

pub fn detect_language(text: &str) -> &'static str {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return "en";
    }

    let mut cjk = 0usize;
    let mut trad = 0usize;
    let mut kana = 0usize;
    let mut hangul = 0usize;
    let mut cyrillic = 0usize;
    let mut arabic = 0usize;
    let mut latin = 0usize;

    let mut de_diac = 0usize;
    let mut es_diac = 0usize;
    let mut pt_diac = 0usize;
    let mut fr_diac = 0usize;
    let mut it_diac = 0usize;

    for ch in trimmed.chars() {
        if is_kana(ch) {
            kana += 1;
        } else if is_hangul(ch) {
            hangul += 1;
        } else if is_cjk_ideograph(ch) {
            cjk += 1;
            if TRADITIONAL_ONLY_CHARS.contains(ch) {
                trad += 1;
            }
        } else if is_cyrillic(ch) {
            cyrillic += 1;
        } else if is_arabic(ch) {
            arabic += 1;
        } else if ch.is_alphabetic() {
            latin += 1;
            match ch.to_lowercase().next().unwrap_or(ch) {
                'ä' | 'ö' | 'ü' | 'ß' => de_diac += 1,
                'ñ' | '¿' | '¡' => es_diac += 2,
                'ã' | 'õ' => pt_diac += 2,
                'ç' => {
                    fr_diac += 1;
                    pt_diac += 1;
                }
                'œ' | 'ê' | 'ë' | 'î' | 'ï' | 'û' | 'ù' => fr_diac += 1,
                'é' | 'è' | 'à' => {
                    fr_diac += 1;
                    it_diac += 1;
                }
                'ì' | 'ò' => it_diac += 1,
                'á' | 'í' | 'ó' | 'ú' => {
                    es_diac += 1;
                    pt_diac += 1;
                }
                _ => {}
            }
        }
    }

    // 1. Non-Latin scripts (highly deterministic)
    if kana > 0 && (kana * 4 >= cjk || kana >= 2) {
        return "ja";
    }
    if hangul >= 2 || (hangul > 0 && hangul >= latin && hangul >= cjk) {
        return "ko";
    }
    if cyrillic >= 2 && cyrillic >= latin {
        return "ru";
    }
    if arabic >= 2 && arabic >= latin {
        return "ar";
    }
    if cjk > 0 && cjk * 2 >= latin {
        if trad >= 2 && trad * 4 >= cjk {
            return "zh_tw";
        }
        return "zh_cn";
    }

    // 2. Latin-script languages: combine diacritic hints & high-frequency stopwords
    let lower = trimmed.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic() && c != '\'')
        .filter(|w| !w.is_empty())
        .collect();

    let count_matches = |list: &[&str]| -> usize {
        words.iter().filter(|w| list.contains(w)).count()
    };

    let en_score = count_matches(&[
        "the", "and", "is", "are", "was", "were", "that", "this", "with", "from", "have", "has",
        "for", "not", "you", "your", "will", "can", "but", "they", "what", "which", "there",
    ]) * 2;
    let fr_score = fr_diac * 2
        + count_matches(&[
            "le", "la", "les", "des", "une", "est", "pour", "dans", "avec", "pas", "que", "qui",
            "nous", "vous", "sur", "sont", "mais", "comme", "tout", "être",
        ]) * 2;
    let de_score = de_diac * 3
        + count_matches(&[
            "der", "die", "das", "und", "ist", "nicht", "ein", "eine", "mit", "den", "auf", "für",
            "von", "dem", "des", "sich", "auch", "wie", "oder", "aber", "werden",
        ]) * 2;
    let es_score = es_diac * 2
        + count_matches(&[
            "el", "la", "los", "las", "que", "por", "para", "con", "una", "del", "pero", "como",
            "más", "este", "esta", "son", "está", "también", "cuando", "muy",
        ]) * 2;
    let it_score = it_diac * 2
        + count_matches(&[
            "il", "lo", "gli", "che", "per", "con", "sono", "della", "delle", "degli", "nel",
            "nella", "anche", "come", "questo", "questa", "non", "più", "tutto", "essere",
        ]) * 2;
    let pt_score = pt_diac * 2
        + count_matches(&[
            "os", "as", "que", "para", "com", "uma", "não", "por", "mais", "como", "dos", "das",
            "pelo", "pela", "isso", "está", "são", "também", "muito", "sobre",
        ]) * 2;

    let candidates = [
        ("en", en_score),
        ("fr", fr_score),
        ("de", de_score),
        ("es", es_score),
        ("it", it_score),
        ("pt_pt", pt_score),
    ];

    candidates
        .into_iter()
        .max_by_key(|&(_, score)| score)
        .filter(|&(_, score)| score > 0)
        .map(|(lang, _)| lang)
        .unwrap_or("en")
}
