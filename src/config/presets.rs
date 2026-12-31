#[derive(Debug, Clone, Copy)]
pub struct AiProviderPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub badge: &'static str,
    pub endpoint: &'static str,
    pub default_model: &'static str,
    pub suggested_models: &'static [&'static str],
    pub key_url: &'static str,
    pub placeholder: &'static str,
}

pub const OPENAI_PRESETS: &[AiProviderPreset] = &[
    AiProviderPreset {
        id: "deepseek",
        name: "DeepSeek",
        badge: "高性价比",
        endpoint: "https://api.deepseek.com/v1/chat/completions",
        default_model: "deepseek-chat",
        suggested_models: &["deepseek-chat", "deepseek-reasoner"],
        key_url: "https://platform.deepseek.com/api_keys",
        placeholder: "sk-...",
    },
    AiProviderPreset {
        id: "openai",
        name: "OpenAI",
        badge: "官方",
        endpoint: "https://api.openai.com/v1/chat/completions",
        default_model: "gpt-4o-mini",
        suggested_models: &["gpt-4o-mini", "gpt-4o", "gpt-4.1-mini", "gpt-4.1-nano"],
        key_url: "https://platform.openai.com/api-keys",
        placeholder: "sk-...",
    },
    AiProviderPreset {
        id: "siliconflow",
        name: "硅基流动",
        badge: "免费模型多",
        endpoint: "https://api.siliconflow.cn/v1/chat/completions",
        default_model: "Qwen/Qwen2.5-7B-Instruct",
        suggested_models: &[
            "Qwen/Qwen2.5-7B-Instruct",
            "Qwen/Qwen2.5-72B-Instruct",
            "deepseek-ai/DeepSeek-V3",
            "THUDM/glm-4-9b-chat",
        ],
        key_url: "https://cloud.siliconflow.cn/account/ak",
        placeholder: "sk-...",
    },
    AiProviderPreset {
        id: "openrouter",
        name: "OpenRouter",
        badge: "多模型聚合",
        endpoint: "https://openrouter.ai/api/v1/chat/completions",
        default_model: "google/gemini-2.5-flash",
        suggested_models: &[
            "google/gemini-2.5-flash",
            "openai/gpt-4o-mini",
            "anthropic/claude-3.5-haiku",
            "deepseek/deepseek-chat",
        ],
        key_url: "https://openrouter.ai/keys",
        placeholder: "sk-or-...",
    },
    AiProviderPreset {
        id: "zhipu",
        name: "智谱 BigModel",
        badge: "免费 Flash",
        endpoint: "https://open.bigmodel.cn/api/paas/v4/chat/completions",
        default_model: "glm-4-flash",
        suggested_models: &["glm-4-flash", "glm-4.5-flash", "glm-4.5-air", "glm-4-plus"],
        key_url: "https://open.bigmodel.cn/usercenter/apikeys",
        placeholder: "API Key",
    },
    AiProviderPreset {
        id: "qwen",
        name: "通义千问",
        badge: "阿里云百炼",
        endpoint: "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions",
        default_model: "qwen-turbo",
        suggested_models: &["qwen-turbo", "qwen-plus", "qwen-max", "qwen-mt-turbo"],
        key_url: "https://bailian.console.aliyun.com/?apiKey=1",
        placeholder: "sk-...",
    },
    AiProviderPreset {
        id: "moonshot",
        name: "Kimi",
        badge: "长文本",
        endpoint: "https://api.moonshot.cn/v1/chat/completions",
        default_model: "moonshot-v1-8k",
        suggested_models: &["moonshot-v1-8k", "moonshot-v1-32k", "kimi-k2-0711-preview"],
        key_url: "https://platform.moonshot.cn/console/api-keys",
        placeholder: "sk-...",
    },
    AiProviderPreset {
        id: "doubao",
        name: "豆包方舟",
        badge: "字节跳动",
        endpoint: "https://ark.cn-beijing.volces.com/api/v3/chat/completions",
        default_model: "doubao-1-5-lite-32k-250115",
        suggested_models: &["doubao-1-5-lite-32k-250115", "doubao-1-5-pro-32k-250115"],
        key_url: "https://console.volcengine.com/ark",
        placeholder: "API Key",
    },
    AiProviderPreset {
        id: "groq",
        name: "Groq",
        badge: "极速推理",
        endpoint: "https://api.groq.com/openai/v1/chat/completions",
        default_model: "llama-3.3-70b-versatile",
        suggested_models: &["llama-3.3-70b-versatile", "llama-3.1-8b-instant", "qwen-qwq-32b"],
        key_url: "https://console.groq.com/keys",
        placeholder: "gsk_...",
    },
    AiProviderPreset {
        id: "custom",
        name: "自定义兼容",
        badge: "OpenAI 协议",
        endpoint: "https://api.openai.com/v1/chat/completions",
        default_model: "gpt-4o-mini",
        suggested_models: &["gpt-4o-mini", "gpt-4o", "deepseek-chat"],
        key_url: "",
        placeholder: "sk-...",
    },
];

pub const GEMINI_SUGGESTED_MODELS: &[&str] = &[
    "gemini-2.5-flash",
    "gemini-2.5-pro",
    "gemini-2.0-flash",
    "gemini-2.0-flash-lite",
];

pub const OLLAMA_SUGGESTED_MODELS: &[&str] = &[
    "qwen2.5:7b",
    "gemma3:4b",
    "llama3.2:3b",
    "deepseek-r1:7b",
];

#[derive(Debug, Clone, Copy)]
pub struct PromptStylePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub system: &'static str,
    pub user: &'static str,
}

pub const PROMPT_STYLES: &[PromptStylePreset] = &[
    PromptStylePreset {
        id: "general",
        label: "通用流畅",
        system: "You are a professional translation engine. Translate the text into natural, accurate, and fluent $to without machine-translation tone. Output ONLY the translated text.",
        user: "Translate into $to:\n\"\"\"\n$text\n\"\"\"",
    },
    PromptStylePreset {
        id: "academic",
        label: "学术严谨",
        system: "You are an expert academic translator. Translate into formal, rigorous $to suitable for peer-reviewed papers, preserving technical terminology accurately. Output ONLY the translated text.",
        user: "Translate into academic $to:\n\"\"\"\n$text\n\"\"\"",
    },
    PromptStylePreset {
        id: "colloquial",
        label: "日常口语",
        system: "You are a native bilingual speaker. Translate into natural, idiomatic, everyday conversational $to. Output ONLY the translated text.",
        user: "Translate into natural conversational $to:\n\"\"\"\n$text\n\"\"\"",
    },
    PromptStylePreset {
        id: "technical",
        label: "技术文档",
        system: "You are a senior software engineer and technical translator. Translate into clear $to while keeping code identifiers, CLI flags, API names, and Markdown formatting intact. Output ONLY the translated text.",
        user: "Translate into $to:\n\"\"\"\n$text\n\"\"\"",
    },
    PromptStylePreset {
        id: "concise",
        label: "精简直译",
        system: "Translate accurately and concisely into $to. Output ONLY the translated result with no quotes or notes.",
        user: "$text",
    },
];

pub fn build_prompt_pair(style_id: &str) -> (String, String) {
    let tpl = PROMPT_STYLES
        .iter()
        .find(|p| p.id == style_id)
        .unwrap_or(&PROMPT_STYLES[0]);
    (tpl.system.to_string(), tpl.user.to_string())
}
