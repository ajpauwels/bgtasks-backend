use std::{thread, time::Duration};

use aws_sdk_dynamodb::types::AttributeValue;
use aws_sdk_sns::operation::get_endpoint_attributes::GetEndpointAttributesError;
use aws_smithy_runtime_api::client::result::SdkError;
use chrono::{serde::ts_milliseconds, DateTime, Utc};
use lambda_http::{Body, Error, Request, RequestExt, RequestPayloadExt, Response};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::errors::{
    DeviceIdNotFoundError, DynamoDBGetItemError, DynamoDBPutItemError, IncorrectBodyError,
    PathNotFoundError, RequestNotJsonError, ResponseNotJsonError,
    SNSCreatePlatformEndpointArnNotReturnedError, SNSCreatePlatformEndpointError,
    SNSEndpointAttributesNotReturnedError, SNSGetEndpointAttributesError,
    SNSSetEndpointAttributesError,
};

const DDB_DEVICE_BGTASK_PROCESSING_TIMESTAMPS_TABLE_NAME: &str =
    "bgtasks-backend-device-bgtask-processing-timestamps";
const DDB_DEVICE_BGTASK_APPREFRESH_TIMESTAMPS_TABLE_NAME: &str =
    "bgtasks-backend-device-bgtask-apprefresh-timestamps";
const DDB_DEVICE_METADATAS_TABLE_NAME: &str = "bgtasks-backend-device-metadatas";
const DDB_DEVICE_TOKENS_TABLE_NAME: &str = "bgtasks-backend-device-sns-platform-endpoint-arns";
const DDB_DEVICE_NOTIFICATION_STATUS_TABLE_NAME: &str =
    "bgtasks-backend-device-notification-statuses";
const SNS_PLATFORM_APPLICATION_ARN_DEV: &str =
    "arn:aws:sns:eu-west-1:184725390146:app/APNS_SANDBOX/bgtasks-dev";

#[derive(Deserialize)]
struct WaitBody {
    interval_millis: u64,
}

#[derive(Serialize)]
struct WaitResponse {}

#[derive(Deserialize)]
struct RegisterDeviceMetadataBody {
    system_name: String,
    system_version: String,
    model: String,
}

#[derive(Serialize)]
struct RegisterDeviceMetadataResponse {}

#[derive(Deserialize)]
struct RecordDeviceBgTaskBody {
    #[serde(with = "ts_milliseconds")]
    unix_ts_millis: DateTime<Utc>,
    battery_level: f32,
    battery_state: String,
    task_num: i64,
    connectivity: String,
}

#[derive(Serialize)]
struct RecordDeviceBgTaskResponse {}

#[derive(Deserialize)]
struct RegisterDeviceNotificationStatusBody {
    authorized: bool,
}

#[derive(Serialize)]
struct RegisterDeviceNotificationStatusResponse {}

#[derive(Deserialize)]
struct RegisterDeviceTokenBody {
    token: String,
}

#[derive(Serialize)]
struct RegisterDeviceTokenResponse {}

/// Main handler
pub(crate) async fn function_handler(event: Request) -> Result<Response<Body>, Error> {
    let path = event.uri().path();
    println!("received request for {}", path);
    let device_token_re = Regex::new(
        r"^/(test-invoke-stage|prod)/device/[\w]{8}-[\w]{4}-[\w]{4}-[\w]{4}-[\w]{12}/token$",
    )
    .unwrap();
    let device_notification_status_re = Regex::new(r"^/(test-invoke-stage|prod)/device/[\w]{8}-[\w]{4}-[\w]{4}-[\w]{4}-[\w]{12}/notification/status$").unwrap();
    let device_metadata_re = Regex::new(
        r"^/(test-invoke-stage|prod)/device/[\w]{8}-[\w]{4}-[\w]{4}-[\w]{4}-[\w]{12}/metadata",
    )
    .unwrap();
    let device_bgtask_processing_re = Regex::new(r"^/(test-invoke-stage|prod)/device/[\w]{8}-[\w]{4}-[\w]{4}-[\w]{4}-[\w]{12}/bgtask/processing").unwrap();
    let device_bgtask_apprefresh_re = Regex::new(r"^/(test-invoke-stage|prod)/device/[\w]{8}-[\w]{4}-[\w]{4}-[\w]{4}-[\w]{12}/bgtask/apprefresh").unwrap();
    let wait_re = Regex::new(r"^/(test-invoke-stage|prod)/wait$").unwrap();
    if device_metadata_re.is_match(path) {
        let device_id = event
            .path_parameters_ref()
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?
            .first("device_id")
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?;
        match event.json::<RegisterDeviceMetadataBody>() {
            Ok(Some(body)) => {
                println!(
                    "system_name = {}, system_version = {}, model = {}",
                    body.system_name, body.system_version, body.model
                );
                let config = aws_config::load_from_env().await;
                let ddb_client = aws_sdk_dynamodb::Client::new(&config);
                ddb_client
                    .put_item()
                    .table_name(DDB_DEVICE_METADATAS_TABLE_NAME)
                    .item("device_id", AttributeValue::S(device_id.to_owned()))
                    .item("platform", AttributeValue::S("ios".to_owned()))
                    .item(
                        "server_unix_ts_millis",
                        AttributeValue::N(Utc::now().timestamp_millis().to_string()),
                    )
                    .item("system_name", AttributeValue::S(body.system_name))
                    .item("system_version", AttributeValue::S(body.system_version))
                    .item("model", AttributeValue::S(body.model))
                    .send()
                    .await
                    .map_err(DynamoDBPutItemError::from)?;
                Ok(Response::builder()
                    .status(200)
                    .header("content-type", "text/html")
                    .body(
                        serde_json::to_string(&RegisterDeviceMetadataResponse {})
                            .map_err(ResponseNotJsonError::from)?
                            .into(),
                    )
                    .map_err(Box::new)?)
            }
            Ok(None) => Err(Box::new(IncorrectBodyError {})),
            Err(e) => Err(Box::<RequestNotJsonError>::new(e.into())),
        }
    } else if device_token_re.is_match(path) {
        let device_id = event
            .path_parameters_ref()
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?
            .first("device_id")
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?;
        match event.json::<RegisterDeviceTokenBody>() {
            Ok(Some(body)) => {
                println!("token = {}", body.token);
                let config = aws_config::load_from_env().await;
                let ddb_client = aws_sdk_dynamodb::Client::new(&config);
                let sns_client = aws_sdk_sns::Client::new(&config);

                // Fetch the endpoint arn from dynamodb, creating
                // entries in both sns and dynamodb if it doesn't
                // exist
                let endpoint_arn = match ddb_client
                    .get_item()
                    .table_name(DDB_DEVICE_TOKENS_TABLE_NAME)
                    .key("device_id", AttributeValue::S(device_id.to_owned()))
                    .projection_expression("sns_platform_endpoint_arn")
                    .send()
                    .await
                    .map_err(DynamoDBGetItemError::from)?
                    .item
                    .and_then(
                        |mut entry| match entry.remove("sns_platform_endpoint_arn") {
                            Some(AttributeValue::S(arn)) => Some(arn),
                            _ => None,
                        },
                    ) {
                    Some(arn) => arn,
                    None => {
                        let arn = sns_client
                            .create_platform_endpoint()
                            .platform_application_arn(SNS_PLATFORM_APPLICATION_ARN_DEV)
                            .token(body.token.clone())
                            .custom_user_data(device_id)
                            .send()
                            .await
                            .map_err(SNSCreatePlatformEndpointError::from)?
                            .endpoint_arn
                            .ok_or(SNSCreatePlatformEndpointArnNotReturnedError {})?;
                        ddb_client
                            .put_item()
                            .table_name(DDB_DEVICE_TOKENS_TABLE_NAME)
                            .item("device_id", AttributeValue::S(device_id.to_owned()))
                            .item("sns_platform_endpoint_arn", AttributeValue::S(arn.clone()))
                            .send()
                            .await
                            .map_err(DynamoDBPutItemError::from)?;
                        arn
                    }
                };

                // Fetch the endpoint attributes using the arn,
                // creating a new endpoint and updating dynamodb if
                // the arn no longer exists, and updating the endpoint
                // if it has an outdated token
                match sns_client
                    .get_endpoint_attributes()
                    .endpoint_arn(&endpoint_arn)
                    .send()
                    .await
                {
                    Ok(output) => match output.attributes {
                        Some(attributes) => {
                            match (attributes.get("Token"), attributes.get("Enabled")) {
                                (Some(existing_token), Some(enabled)) => {
                                    if body.token != *existing_token || enabled != "true" {
                                        sns_client
                                            .set_endpoint_attributes()
                                            .endpoint_arn(&endpoint_arn)
                                            .attributes("Token", body.token)
                                            .attributes("Enabled", "true")
                                            .send()
                                            .await
                                            .map_err(SNSSetEndpointAttributesError::from)?;
                                        Ok(Response::builder()
                                            .status(200)
                                            .header("content-type", "text/html")
                                            .body(
                                                serde_json::to_string(
                                                    &RegisterDeviceTokenResponse {},
                                                )
                                                .map_err(ResponseNotJsonError::from)?
                                                .into(),
                                            )
                                            .map_err(Box::new)?)
                                    } else {
                                        Ok(Response::builder()
                                            .status(200)
                                            .header("content-type", "text/html")
                                            .body(
                                                serde_json::to_string(
                                                    &RegisterDeviceTokenResponse {},
                                                )
                                                .map_err(ResponseNotJsonError::from)?
                                                .into(),
                                            )
                                            .map_err(Box::new)?)
                                    }
                                }
                                _ => Err(Box::new(SNSEndpointAttributesNotReturnedError {})),
                            }
                        }
                        None => Err(Box::new(SNSEndpointAttributesNotReturnedError {})),
                    },
                    Err(SdkError::ServiceError(se)) => match se.err() {
                        GetEndpointAttributesError::NotFoundException(_) => {
                            let arn = sns_client
                                .create_platform_endpoint()
                                .platform_application_arn(SNS_PLATFORM_APPLICATION_ARN_DEV)
                                .token(body.token)
                                .custom_user_data(device_id)
                                .send()
                                .await
                                .map_err(SNSCreatePlatformEndpointError::from)?
                                .endpoint_arn
                                .ok_or(SNSCreatePlatformEndpointArnNotReturnedError {})?;
                            ddb_client
                                .put_item()
                                .table_name(DDB_DEVICE_TOKENS_TABLE_NAME)
                                .item("device_id", AttributeValue::S(device_id.to_owned()))
                                .item("sns_platform_endpoint_arn", AttributeValue::S(arn.clone()))
                                .send()
                                .await
                                .map_err(DynamoDBPutItemError::from)?;
                            Ok(Response::builder()
                                .status(200)
                                .header("content-type", "text/html")
                                .body(
                                    serde_json::to_string(&RegisterDeviceTokenResponse {})
                                        .map_err(ResponseNotJsonError::from)?
                                        .into(),
                                )
                                .map_err(Box::new)?)
                        }
                        _ => Err(Box::new(SNSGetEndpointAttributesError::from(
                            SdkError::ServiceError(se),
                        ))),
                    },
                    Err(e) => Err(Box::new(SNSGetEndpointAttributesError::from(e))),
                }
            }
            Ok(None) => Err(Box::new(IncorrectBodyError {})),
            Err(e) => Err(Box::<RequestNotJsonError>::new(e.into())),
        }
    } else if device_notification_status_re.is_match(path) {
        let device_id = event
            .path_parameters_ref()
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?
            .first("device_id")
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?;
        match event.json::<RegisterDeviceNotificationStatusBody>() {
            Ok(Some(body)) => {
                println!("authorized = {}", body.authorized);
                let config = aws_config::load_from_env().await;
                let ddb_client = aws_sdk_dynamodb::Client::new(&config);
                ddb_client
                    .put_item()
                    .table_name(DDB_DEVICE_NOTIFICATION_STATUS_TABLE_NAME)
                    .item("device_id", AttributeValue::S(device_id.to_owned()))
                    .item("authorized", AttributeValue::Bool(body.authorized))
                    .send()
                    .await
                    .map_err(DynamoDBPutItemError::from)?;
                Ok(Response::builder()
                    .status(200)
                    .header("content-type", "text/html")
                    .body(
                        serde_json::to_string(&RegisterDeviceNotificationStatusResponse {})
                            .map_err(ResponseNotJsonError::from)?
                            .into(),
                    )
                    .map_err(Box::new)?)
            }
            Ok(None) => Err(Box::new(IncorrectBodyError {})),
            Err(e) => Err(Box::<RequestNotJsonError>::new(e.into())),
        }
    } else if wait_re.is_match(path) {
        match event.json::<WaitBody>() {
            Ok(Some(body)) => {
                println!("interval_millis = {}", body.interval_millis);
                if body.interval_millis > 0 {
                    let two_seconds = Duration::from_millis(body.interval_millis);
                    thread::sleep(two_seconds);
                }
                Ok(Response::builder()
                    .status(200)
                    .header("content-type", "text/html")
                    .body(
                        serde_json::to_string(&WaitResponse {})
                            .map_err(ResponseNotJsonError::from)?
                            .into(),
                    )
                    .map_err(Box::new)?)
            }
            Ok(None) => Err(Box::new(IncorrectBodyError {})),
            Err(e) => Err(Box::<RequestNotJsonError>::new(e.into())),
        }
    } else if device_bgtask_processing_re.is_match(path) {
        let device_id = event
            .path_parameters_ref()
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?
            .first("device_id")
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?;
        match event.json::<RecordDeviceBgTaskBody>() {
            Ok(Some(body)) => {
                println!(
                    "unix_ts_millis = {}, battery_level = {}, battery_state = {}, task_num = {}, connectivity = {}",
                    body.battery_level, body.battery_state, body.unix_ts_millis, body.task_num, body.connectivity
                );
                let config = aws_config::load_from_env().await;
                let ddb_client = aws_sdk_dynamodb::Client::new(&config);
                ddb_client
                    .put_item()
                    .table_name(DDB_DEVICE_BGTASK_PROCESSING_TIMESTAMPS_TABLE_NAME)
                    .item("device_id", AttributeValue::S(device_id.to_owned()))
                    .item(
                        "client_unix_ts_millis",
                        AttributeValue::N(body.unix_ts_millis.timestamp_millis().to_string()),
                    )
                    .item(
                        "server_unix_ts_millis",
                        AttributeValue::N(Utc::now().timestamp_millis().to_string()),
                    )
                    .item(
                        "battery_level",
                        AttributeValue::N(body.battery_level.to_string()),
                    )
                    .item("battery_state", AttributeValue::S(body.battery_state))
                    .item("task_num", AttributeValue::N(body.task_num.to_string()))
                    .item("connectivity", AttributeValue::S(body.connectivity))
                    .send()
                    .await
                    .map_err(DynamoDBPutItemError::from)?;
                Ok(Response::builder()
                    .status(200)
                    .header("content-type", "text/html")
                    .body(
                        serde_json::to_string(&RecordDeviceBgTaskResponse {})
                            .map_err(ResponseNotJsonError::from)?
                            .into(),
                    )
                    .map_err(Box::new)?)
            }
            Ok(None) => Err(Box::new(IncorrectBodyError {})),
            Err(e) => Err(Box::<RequestNotJsonError>::new(e.into())),
        }
    } else if device_bgtask_apprefresh_re.is_match(path) {
        let device_id = event
            .path_parameters_ref()
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?
            .first("device_id")
            .ok_or(DeviceIdNotFoundError {
                path: path.to_owned(),
            })?;
        match event.json::<RecordDeviceBgTaskBody>() {
            Ok(Some(body)) => {
                println!(
                    "unix_ts_millis = {}, battery_level = {}, battery_state = {}, task_num = {}, connectivity = {}",
                    body.battery_level, body.battery_state, body.unix_ts_millis, body.task_num, body.connectivity
                );
                let config = aws_config::load_from_env().await;
                let ddb_client = aws_sdk_dynamodb::Client::new(&config);
                ddb_client
                    .put_item()
                    .table_name(DDB_DEVICE_BGTASK_APPREFRESH_TIMESTAMPS_TABLE_NAME)
                    .item("device_id", AttributeValue::S(device_id.to_owned()))
                    .item(
                        "client_unix_ts_millis",
                        AttributeValue::N(body.unix_ts_millis.timestamp_millis().to_string()),
                    )
                    .item(
                        "server_unix_ts_millis",
                        AttributeValue::N(Utc::now().timestamp_millis().to_string()),
                    )
                    .item(
                        "battery_level",
                        AttributeValue::N(body.battery_level.to_string()),
                    )
                    .item("battery_state", AttributeValue::S(body.battery_state))
                    .item("task_num", AttributeValue::N(body.task_num.to_string()))
                    .item("connectivity", AttributeValue::S(body.connectivity))
                    .send()
                    .await
                    .map_err(DynamoDBPutItemError::from)?;
                Ok(Response::builder()
                    .status(200)
                    .header("content-type", "text/html")
                    .body(
                        serde_json::to_string(&RecordDeviceBgTaskResponse {})
                            .map_err(ResponseNotJsonError::from)?
                            .into(),
                    )
                    .map_err(Box::new)?)
            }
            Ok(None) => Err(Box::new(IncorrectBodyError {})),
            Err(e) => Err(Box::<RequestNotJsonError>::new(e.into())),
        }
    } else {
        Err(Box::new(PathNotFoundError {
            path: path.to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lambda_http::{Request, RequestExt};
    use std::collections::HashMap;

    #[tokio::test]
    async fn test_generic_http_handler() {
        let request = Request::default();

        let response = function_handler(request).await.unwrap();
        assert_eq!(response.status(), 200);

        let body_bytes = response.body().to_vec();
        let body_string = String::from_utf8(body_bytes).unwrap();

        assert_eq!(
            body_string,
            "Hello world, this is an AWS Lambda HTTP request"
        );
    }

    #[tokio::test]
    async fn test_http_handler_with_query_string() {
        let mut query_string_parameters: HashMap<String, String> = HashMap::new();
        query_string_parameters.insert("name".into(), "bgtasks-backend".into());

        let request = Request::default().with_query_string_parameters(query_string_parameters);

        let response = function_handler(request).await.unwrap();
        assert_eq!(response.status(), 200);

        let body_bytes = response.body().to_vec();
        let body_string = String::from_utf8(body_bytes).unwrap();

        assert_eq!(
            body_string,
            "Hello bgtasks-backend, this is an AWS Lambda HTTP request"
        );
    }
}
