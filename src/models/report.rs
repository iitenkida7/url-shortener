use laravel::model::model;
use laravel::time::Timestamp;

/// 部屋の通報。1 人（訪問者トークン）1 回。
#[model]
pub struct Report {
    pub id: i64,
    pub link_id: i64,
    #[serde(skip)]
    pub reporter: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
