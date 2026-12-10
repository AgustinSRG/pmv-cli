// Related media commands

use crate::{
    api::{
        api_call_get_media, api_call_get_related_media, api_call_get_tags,
        api_call_related_media_add, api_call_related_media_move, api_call_related_media_remove,
        api_call_related_media_set,
    },
    commands::{get_vault_url, logout::do_logout, print_request_error, CommandGlobalOptions},
    models::{
        tags_map_from_list, tags_names_from_ids, AlbumMediaBody, AlbumMoveMediaBody, MediaListItem,
        RelatedMediaSetListBody,
    },
    tools::{
        ensure_login, identifier_to_string, parse_identifier, parse_vault_uri, print_table,
        render_media_duration, to_csv_string,
    },
};
use clap::Subcommand;
use reqwest::StatusCode;
use std::process;

#[derive(Subcommand)]
pub enum RelatedMediaCommand {
    /// Gets related media
    Get {
        /// Media asset ID
        media: String,

        /// Extended version of the results table
        #[arg(short, long)]
        extended: bool,

        /// CSV format
        #[arg(short, long)]
        csv: bool,
    },

    /// Sets related media
    Set {
        /// Media asset ID
        media: String,

        /// List of related media IDs, separated by commas
        related: String,
    },

    /// Adds a media asset to a related media list
    Add {
        /// Media asset ID
        media: String,

        /// Related media asset ID
        related_media: String,
    },

    /// Removes a media asset from a related media list
    Remove {
        /// Media asset ID
        media: String,

        /// Related media asset ID
        related_media: String,
    },

    /// Changes the position of a media asset inside a related media list
    SetPosition {
        /// Media asset ID
        media: String,

        /// Related media asset ID
        related_media: String,

        /// New position for the related media asset, starting at 1
        position: u32,
    },
}

pub async fn run_related_media_cmd(global_opts: CommandGlobalOptions, cmd: RelatedMediaCommand) {
    match cmd {
        RelatedMediaCommand::Get {
            media,
            extended,
            csv,
        } => {
            run_cmd_get_media_related(global_opts, media, csv, extended).await;
        }
        RelatedMediaCommand::Set { media, related } => {
            run_cmd_media_set_related(global_opts, media, related).await;
        }
        RelatedMediaCommand::Add {
            media,
            related_media,
        } => {
            run_cmd_related_media_add(global_opts, media, related_media).await;
        }
        RelatedMediaCommand::Remove {
            media,
            related_media,
        } => {
            run_cmd_related_media_remove(global_opts, media, related_media).await;
        }
        RelatedMediaCommand::SetPosition {
            media,
            related_media,
            position,
        } => {
            run_cmd_related_media_change_position(global_opts, media, related_media, position)
                .await;
        }
    }
}

pub async fn run_cmd_get_media_related(
    global_opts: CommandGlobalOptions,
    media: String,
    csv: bool,
    extended: bool,
) {
    let url_parse_res = parse_vault_uri(get_vault_url(&global_opts.vault_url));

    if url_parse_res.is_err() {
        match url_parse_res.err().unwrap() {
            crate::tools::VaultURIParseError::InvalidProtocol => {
                eprintln!("Invalid vault URL provided. Must be an HTTP or HTTPS URL.");
            }
            crate::tools::VaultURIParseError::URLError(e) => {
                let err_msg = e.to_string();
                eprintln!("Invalid vault URL provided: {err_msg}");
            }
        }

        process::exit(1);
    }

    let mut vault_url = url_parse_res.unwrap();

    let logout_after_operation = vault_url.is_login();
    let login_result = ensure_login(&vault_url, &None, global_opts.debug).await;

    if login_result.is_err() {
        process::exit(1);
    }

    vault_url = login_result.unwrap();

    // Params

    let media_id_res = parse_identifier(&media);
    let media_id: u64 = match media_id_res {
        Ok(id) => id,
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid media identifier specified.");
            process::exit(1);
        }
    };

    // Get tags

    let tags_res = api_call_get_tags(&vault_url, global_opts.debug).await;

    if tags_res.is_err() {
        if logout_after_operation {
            let logout_res = do_logout(&global_opts, &vault_url).await;

            match logout_res {
                Ok(_) => {}
                Err(_) => {
                    process::exit(1);
                }
            }
        }
        print_request_error(tags_res.err().unwrap());
        process::exit(1);
    }

    let tags = tags_map_from_list(&tags_res.unwrap());

    // Call API

    let api_res = api_call_get_related_media(&vault_url, media_id, global_opts.debug).await;

    match api_res {
        Ok(media_data) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }

            let related_media: Vec<MediaListItem> = match media_data.related {
                Some(r) => r.clone(),
                None => Vec::new(),
            };

            if csv {
                println!();
                if !extended {
                    println!("\"Id\",\"Type\",\"Title\"");

                    for item in related_media.iter() {
                        let row_id = item.id.to_string();
                        let row_type = to_csv_string(&item.media_type.to_type_string());
                        let row_title = to_csv_string(&item.title);
                        println!("{row_id},{row_type},{row_title}");
                    }
                } else {
                    println!("\"Id\",\"Type\",\"Title\",\"Tags\",\"Duration\"");

                    for item in related_media.iter() {
                        let row_id = item.id.to_string();
                        let row_type = to_csv_string(&item.media_type.to_type_string());
                        let row_title = to_csv_string(&item.title);
                        let row_tags =
                            to_csv_string(&tags_names_from_ids(&item.tags, &tags).join(" "));
                        let row_duration =
                            render_media_duration(item.media_type, item.duration.unwrap_or(0.0));

                        println!("{row_id},{row_type},{row_title},{row_tags},{row_duration}");
                    }
                }
            } else if !extended {
                let table_head: Vec<String> =
                    vec!["Id".to_string(), "Type".to_string(), "Title".to_string()];
                let mut table_body: Vec<Vec<String>> = Vec::with_capacity(related_media.len());

                for item in related_media.iter() {
                    table_body.push(vec![
                        identifier_to_string(item.id).clone(),
                        item.media_type.to_type_string(),
                        to_csv_string(&item.title),
                    ]);
                }

                print_table(&table_head, &table_body, false);
            } else {
                let table_head: Vec<String> = vec![
                    "Id".to_string(),
                    "Type".to_string(),
                    "Title".to_string(),
                    "Tags".to_string(),
                    "Duration".to_string(),
                ];
                let mut table_body: Vec<Vec<String>> = Vec::with_capacity(related_media.len());

                for item in related_media.iter() {
                    table_body.push(vec![
                        identifier_to_string(item.id).clone(),
                        item.media_type.to_type_string(),
                        to_csv_string(&item.title),
                        to_csv_string(&tags_names_from_ids(&item.tags, &tags).join(" ")),
                        render_media_duration(item.media_type, item.duration.unwrap_or(0.0)),
                    ]);
                }

                print_table(&table_head, &table_body, false);
            }
        }
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    }
}

pub async fn run_cmd_media_set_related(
    global_opts: CommandGlobalOptions,
    media: String,
    related: String,
) {
    let url_parse_res = parse_vault_uri(get_vault_url(&global_opts.vault_url));

    if url_parse_res.is_err() {
        match url_parse_res.err().unwrap() {
            crate::tools::VaultURIParseError::InvalidProtocol => {
                eprintln!("Invalid vault URL provided. Must be an HTTP or HTTPS URL.");
            }
            crate::tools::VaultURIParseError::URLError(e) => {
                let err_msg = e.to_string();
                eprintln!("Invalid vault URL provided: {err_msg}");
            }
        }

        process::exit(1);
    }

    let mut vault_url = url_parse_res.unwrap();

    let logout_after_operation = vault_url.is_login();
    let login_result = ensure_login(&vault_url, &None, global_opts.debug).await;

    if login_result.is_err() {
        process::exit(1);
    }

    vault_url = login_result.unwrap();

    // Media ID

    let media_id_res = parse_identifier(&media);

    let media_id_param: u64;

    match media_id_res {
        Ok(media_id) => {
            let media_api_res = api_call_get_media(&vault_url, media_id, global_opts.debug).await;

            match media_api_res {
                Ok(_) => {
                    media_id_param = media_id;
                }
                Err(e) => {
                    print_request_error(e);

                    if logout_after_operation {
                        let logout_res = do_logout(&global_opts, &vault_url).await;

                        match logout_res {
                            Ok(_) => {}
                            Err(_) => {
                                process::exit(1);
                            }
                        }
                    }
                    process::exit(1);
                }
            }
        }
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid media asset identifier specified.");
            process::exit(1);
        }
    }

    let related_str: Vec<&str> = related.split(",").filter(|s| !s.is_empty()).collect();
    let mut related: Vec<u64> = Vec::with_capacity(related_str.len());

    for s in related_str {
        match parse_identifier(s) {
            Ok(i) => {
                related.push(i);
            }
            Err(_) => {
                if logout_after_operation {
                    let logout_res = do_logout(&global_opts, &vault_url).await;

                    match logout_res {
                        Ok(_) => {}
                        Err(_) => {
                            process::exit(1);
                        }
                    }
                }
                eprintln!("Invalid media asset identifier specified: {}", s);
                process::exit(1);
            }
        }
    }

    // Call API

    let api_res = api_call_related_media_set(
        &vault_url,
        media_id_param,
        RelatedMediaSetListBody { list: related },
        global_opts.debug,
    )
    .await;

    match api_res {
        Ok(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }

            eprintln!("Successfully updated the related media of #{media_id_param}");
        }
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    }
}

pub async fn run_cmd_related_media_add(
    global_opts: CommandGlobalOptions,
    media: String,
    related_media: String,
) {
    let url_parse_res = parse_vault_uri(get_vault_url(&global_opts.vault_url));

    if url_parse_res.is_err() {
        match url_parse_res.err().unwrap() {
            crate::tools::VaultURIParseError::InvalidProtocol => {
                eprintln!("Invalid vault URL provided. Must be an HTTP or HTTPS URL.");
            }
            crate::tools::VaultURIParseError::URLError(e) => {
                let err_msg = e.to_string();
                eprintln!("Invalid vault URL provided: {err_msg}");
            }
        }

        process::exit(1);
    }

    let mut vault_url = url_parse_res.unwrap();

    let logout_after_operation = vault_url.is_login();
    let login_result = ensure_login(&vault_url, &None, global_opts.debug).await;

    if login_result.is_err() {
        process::exit(1);
    }

    vault_url = login_result.unwrap();

    // Params

    let media_id_res = parse_identifier(&media);
    let media_id: u64 = match media_id_res {
        Ok(id) => id,
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid media identifier specified.");
            process::exit(1);
        }
    };

    // Related Media ID

    let rel_media_id_res = parse_identifier(&related_media);

    let rel_media_id_param: u64;

    match rel_media_id_res {
        Ok(media_id) => {
            let media_api_res = api_call_get_media(&vault_url, media_id, global_opts.debug).await;

            match media_api_res {
                Ok(_) => {
                    rel_media_id_param = media_id;
                }
                Err(e) => {
                    match e {
                        crate::tools::RequestError::StatusCode(_)
                        | crate::tools::RequestError::NetworkError(_)
                        | crate::tools::RequestError::FileSystem(_)
                        | crate::tools::RequestError::Json {
                            message: _,
                            body: _,
                        } => {
                            print_request_error(e);
                        }
                        crate::tools::RequestError::Api {
                            status,
                            code: _,
                            message: _,
                        } => {
                            if status == StatusCode::NOT_FOUND {
                                eprintln!("Could not find the media asset: #{media_id}");
                            } else {
                                print_request_error(e);
                            }
                        }
                    }

                    if logout_after_operation {
                        let logout_res = do_logout(&global_opts, &vault_url).await;

                        match logout_res {
                            Ok(_) => {}
                            Err(_) => {
                                process::exit(1);
                            }
                        }
                    }
                    process::exit(1);
                }
            }
        }
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid related media asset identifier specified.");
            process::exit(1);
        }
    }

    // Get media

    let api_get_res = api_call_get_related_media(&vault_url, media_id, global_opts.debug).await;
    let media_name: String;

    match api_get_res {
        Ok(related_media_data) => {
            media_name = related_media_data.self_media.title;

            // Check if the media is in the album
            let mut media_is_in_list = false;

            if let Some(list) = related_media_data.related {
                for m in list {
                    if m.id == rel_media_id_param {
                        media_is_in_list = true;
                        break;
                    }
                }
            }

            if media_is_in_list {
                if logout_after_operation {
                    let logout_res = do_logout(&global_opts, &vault_url).await;

                    match logout_res {
                        Ok(_) => {}
                        Err(_) => {
                            process::exit(1);
                        }
                    }
                }
                eprintln!("Media asset #{rel_media_id_param} is already inside the related media list of #{media_id}: {media_name}");
                process::exit(1);
            }
        }
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    }

    // Call API

    let api_res = api_call_related_media_add(
        &vault_url,
        media_id,
        AlbumMediaBody {
            media_id: rel_media_id_param,
        },
        global_opts.debug,
    )
    .await;

    match api_res {
        Ok(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }

            eprintln!("Successfully added media asset #{rel_media_id_param} to the related media list of #{media_id}: {media_name}");
        }
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    }
}

pub async fn run_cmd_related_media_remove(
    global_opts: CommandGlobalOptions,
    media: String,
    related_media: String,
) {
    let url_parse_res = parse_vault_uri(get_vault_url(&global_opts.vault_url));

    if url_parse_res.is_err() {
        match url_parse_res.err().unwrap() {
            crate::tools::VaultURIParseError::InvalidProtocol => {
                eprintln!("Invalid vault URL provided. Must be an HTTP or HTTPS URL.");
            }
            crate::tools::VaultURIParseError::URLError(e) => {
                let err_msg = e.to_string();
                eprintln!("Invalid vault URL provided: {err_msg}");
            }
        }

        process::exit(1);
    }

    let mut vault_url = url_parse_res.unwrap();

    let logout_after_operation = vault_url.is_login();
    let login_result = ensure_login(&vault_url, &None, global_opts.debug).await;

    if login_result.is_err() {
        process::exit(1);
    }

    vault_url = login_result.unwrap();

    // Media ID

    let media_id_res = parse_identifier(&media);
    let media_id: u64 = match media_id_res {
        Ok(id) => id,
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid media identifier specified.");
            process::exit(1);
        }
    };

    // Related media ID

    let rel_media_id_res = parse_identifier(&related_media);

    let rel_media_id_param: u64 = match rel_media_id_res {
        Ok(media_id) => media_id,
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid related media asset identifier specified.");
            process::exit(1);
        }
    };

    // Get media

    let api_get_res = api_call_get_related_media(&vault_url, media_id, global_opts.debug).await;
    let media_name: String;

    match api_get_res {
        Ok(related_media_data) => {
            media_name = related_media_data.self_media.title;

            // Check if the media is in the list
            let mut media_is_in_list = false;

            if let Some(list) = related_media_data.related {
                for m in list {
                    if m.id == rel_media_id_param {
                        media_is_in_list = true;
                        break;
                    }
                }
            }

            if !media_is_in_list {
                if logout_after_operation {
                    let logout_res = do_logout(&global_opts, &vault_url).await;

                    match logout_res {
                        Ok(_) => {}
                        Err(_) => {
                            process::exit(1);
                        }
                    }
                }
                eprintln!("Media asset #{rel_media_id_param} is not inside the related media list of #{media_id}: {media_name}");
                process::exit(1);
            }
        }
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    }

    // Call API

    let api_res = api_call_related_media_remove(
        &vault_url,
        media_id,
        AlbumMediaBody {
            media_id: rel_media_id_param,
        },
        global_opts.debug,
    )
    .await;

    match api_res {
        Ok(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }

            eprintln!("Successfully removed media asset #{rel_media_id_param} from related media list of #{media_id}: {media_name}");
        }
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    }
}

pub async fn run_cmd_related_media_change_position(
    global_opts: CommandGlobalOptions,
    media: String,
    related_media: String,
    position: u32,
) {
    let url_parse_res = parse_vault_uri(get_vault_url(&global_opts.vault_url));

    if url_parse_res.is_err() {
        match url_parse_res.err().unwrap() {
            crate::tools::VaultURIParseError::InvalidProtocol => {
                eprintln!("Invalid vault URL provided. Must be an HTTP or HTTPS URL.");
            }
            crate::tools::VaultURIParseError::URLError(e) => {
                let err_msg = e.to_string();
                eprintln!("Invalid vault URL provided: {err_msg}");
            }
        }

        process::exit(1);
    }

    let mut vault_url = url_parse_res.unwrap();

    let logout_after_operation = vault_url.is_login();
    let login_result = ensure_login(&vault_url, &None, global_opts.debug).await;

    if login_result.is_err() {
        process::exit(1);
    }

    vault_url = login_result.unwrap();

    // Params

    let media_id_res = parse_identifier(&media);
    let media_id: u64 = match media_id_res {
        Ok(id) => id,
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid media identifier specified.");
            process::exit(1);
        }
    };

    // Related media ID

    let rel_media_id_res = parse_identifier(&related_media);

    let rel_media_id_param: u64;

    match rel_media_id_res {
        Ok(media_id) => {
            let media_api_res = api_call_get_media(&vault_url, media_id, global_opts.debug).await;

            match media_api_res {
                Ok(_) => {
                    rel_media_id_param = media_id;
                }
                Err(e) => {
                    match e {
                        crate::tools::RequestError::StatusCode(_)
                        | crate::tools::RequestError::NetworkError(_)
                        | crate::tools::RequestError::FileSystem(_)
                        | crate::tools::RequestError::Json {
                            message: _,
                            body: _,
                        } => {
                            print_request_error(e);
                        }
                        crate::tools::RequestError::Api {
                            status,
                            code: _,
                            message: _,
                        } => {
                            if status == StatusCode::NOT_FOUND {
                                eprintln!("Could not find the media asset: #{media_id}");
                            } else {
                                print_request_error(e);
                            }
                        }
                    }

                    if logout_after_operation {
                        let logout_res = do_logout(&global_opts, &vault_url).await;

                        match logout_res {
                            Ok(_) => {}
                            Err(_) => {
                                process::exit(1);
                            }
                        }
                    }
                    process::exit(1);
                }
            }
        }
        Err(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            eprintln!("Invalid related media asset identifier specified.");
            process::exit(1);
        }
    }

    // Get media

    let api_get_res = api_call_get_related_media(&vault_url, media_id, global_opts.debug).await;
    let media_name = match api_get_res {
        Ok(related_media_data) => related_media_data.self_media.title,
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    };

    // Call API

    let api_res = api_call_related_media_move(
        &vault_url,
        media_id,
        AlbumMoveMediaBody {
            media_id: rel_media_id_param,
            position,
        },
        global_opts.debug,
    )
    .await;

    match api_res {
        Ok(_) => {
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }

            eprintln!("Successfully inserted media asset #{rel_media_id_param} into position {position} of related media of #{media_id}: {media_name}");
        }
        Err(e) => {
            print_request_error(e);
            if logout_after_operation {
                let logout_res = do_logout(&global_opts, &vault_url).await;

                match logout_res {
                    Ok(_) => {}
                    Err(_) => {
                        process::exit(1);
                    }
                }
            }
            process::exit(1);
        }
    }
}
