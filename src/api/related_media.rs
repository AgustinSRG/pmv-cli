// Related media API

use crate::{
    models::{AlbumMediaBody, AlbumMoveMediaBody, RelatedMediaResponse, RelatedMediaSetListBody},
    tools::{do_get_request, do_post_request, RequestError, VaultURI},
};

pub async fn api_call_get_related_media(
    url: &VaultURI,
    media: u64,
    debug: bool,
) -> Result<RelatedMediaResponse, RequestError> {
    let body_str = do_get_request(url, format!("/api/media/{media}/related"), debug).await?;

    let parsed_body: Result<RelatedMediaResponse, _> = serde_json::from_str(&body_str);

    if parsed_body.is_err() {
        return Err(RequestError::Json {
            message: parsed_body.err().unwrap().to_string(),
            body: body_str,
        });
    }

    Ok(parsed_body.unwrap())
}

pub async fn api_call_related_media_add(
    url: &VaultURI,
    media: u64,
    req_body: AlbumMediaBody,
    debug: bool,
) -> Result<(), RequestError> {
    do_post_request(
        url,
        format!("/api/media/{media}/related/add"),
        serde_json::to_string(&req_body).unwrap(),
        debug,
    )
    .await?;

    Ok(())
}

pub async fn api_call_related_media_remove(
    url: &VaultURI,
    media: u64,
    req_body: AlbumMediaBody,
    debug: bool,
) -> Result<(), RequestError> {
    do_post_request(
        url,
        format!("/api/media/{media}/related/remove"),
        serde_json::to_string(&req_body).unwrap(),
        debug,
    )
    .await?;

    Ok(())
}

pub async fn api_call_related_media_move(
    url: &VaultURI,
    media: u64,
    req_body: AlbumMoveMediaBody,
    debug: bool,
) -> Result<(), RequestError> {
    do_post_request(
        url,
        format!("/api/media/{media}/related/move"),
        serde_json::to_string(&req_body).unwrap(),
        debug,
    )
    .await?;

    Ok(())
}

pub async fn api_call_related_media_set(
    url: &VaultURI,
    media: u64,
    req_body: RelatedMediaSetListBody,
    debug: bool,
) -> Result<(), RequestError> {
    do_post_request(
        url,
        format!("/api/media/{media}/related/set"),
        serde_json::to_string(&req_body).unwrap(),
        debug,
    )
    .await?;

    Ok(())
}
