// Related media models

use serde::{Deserialize, Serialize};

use crate::models::MediaListItem;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RelatedMediaResponse {
    #[serde(rename = "self")]
    pub self_media: MediaListItem,

    #[serde(rename = "related")]
    pub related: Option<Vec<MediaListItem>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RelatedMediaSetListBody {
    #[serde(rename = "list")]
    pub list: Vec<u64>,
}
