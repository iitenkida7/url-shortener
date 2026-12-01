use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Link {
    pub id: i64,
    pub code: String,
    pub url: String,
    pub host: String,
    #[serde(skip)]
    pub creator: String,
    #[default]
    pub clicks: i64,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Click {
    pub id: i64,
    pub link_id: i64,
    pub visitor: String,
    pub referrer: Option<String>,
    pub browser: String,
    pub os: String,
    pub device: String,
    pub language: Option<String>,
    pub country: Option<String>,
    pub is_bot: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Link {
    pub async fn find_by_code(code: &str) -> laravel::Result<Option<Link>> {
        Link::query().filter(Link::code.eq(code)).first().await
    }
}
