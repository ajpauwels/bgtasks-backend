use std::{error::Error, fmt::Display};

use aws_sdk_dynamodb::{
    config::http::HttpResponse,
    error::{DisplayErrorContext, SdkError},
    operation::{get_item::GetItemError, put_item::PutItemError},
};
use aws_sdk_sns::operation::{
    create_platform_endpoint::CreatePlatformEndpointError,
    get_endpoint_attributes::GetEndpointAttributesError,
    set_endpoint_attributes::SetEndpointAttributesError,
};
use lambda_http::{ext::request::JsonPayloadError, lambda_runtime::Diagnostic};

#[derive(Debug)]
pub struct DeviceIdNotFoundError {
    pub path: String,
}
impl Display for DeviceIdNotFoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "device id not found in request path \"{}\"", self.path)
    }
}
impl Error for DeviceIdNotFoundError {}
impl From<DeviceIdNotFoundError> for Diagnostic {
    fn from(err: DeviceIdNotFoundError) -> Self {
        Diagnostic {
            error_type: "DeviceIdNotFound".into(),
            error_message: err.to_string(),
        }
    }
}

#[derive(Debug)]
pub struct IncorrectBodyError {}
impl Display for IncorrectBodyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "request body did not contain required fields")
    }
}
impl Error for IncorrectBodyError {}
impl From<IncorrectBodyError> for Diagnostic {
    fn from(err: IncorrectBodyError) -> Self {
        Diagnostic {
            error_type: "IncorrectBody".into(),
            error_message: err.to_string(),
        }
    }
}

#[derive(Debug)]
pub struct RequestNotJsonError {
    source: JsonPayloadError,
}
impl Display for RequestNotJsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.source {
            JsonPayloadError::Parsing(error) => write!(f, "failed to parse request body: {error}"),
            _ => write!(f, "failed to parse request body"),
        }
    }
}
impl Error for RequestNotJsonError {}
impl From<RequestNotJsonError> for Diagnostic {
    fn from(err: RequestNotJsonError) -> Self {
        Diagnostic {
            error_type: "RequestNotJson".into(),
            error_message: err.to_string(),
        }
    }
}
impl From<JsonPayloadError> for RequestNotJsonError {
    fn from(value: JsonPayloadError) -> Self {
        RequestNotJsonError { source: value }
    }
}

#[derive(Debug)]
pub struct ResponseNotJsonError {
    source: serde_json::Error,
}
impl Display for ResponseNotJsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "failed to parse response body: {}", self.source)
    }
}
impl Error for ResponseNotJsonError {}
impl From<ResponseNotJsonError> for Diagnostic {
    fn from(err: ResponseNotJsonError) -> Self {
        Diagnostic {
            error_type: "ResponseNotJson".into(),
            error_message: err.to_string(),
        }
    }
}
impl From<serde_json::Error> for ResponseNotJsonError {
    fn from(value: serde_json::Error) -> Self {
        ResponseNotJsonError { source: value }
    }
}

#[derive(Debug)]
pub struct PathNotFoundError {
    pub path: String,
}
impl Display for PathNotFoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "path \"{}\" not found", &self.path)
    }
}
impl Error for PathNotFoundError {}
impl From<PathNotFoundError> for Diagnostic {
    fn from(err: PathNotFoundError) -> Self {
        Diagnostic {
            error_type: "PathNotFound".into(),
            error_message: err.to_string(),
        }
    }
}

#[derive(Debug)]
pub struct DynamoDBPutItemError {
    source: SdkError<PutItemError, HttpResponse>,
}
impl Display for DynamoDBPutItemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "failed to put item in dynamodb: {}",
            DisplayErrorContext(&self.source)
        )
    }
}
impl Error for DynamoDBPutItemError {}
impl From<DynamoDBPutItemError> for Diagnostic {
    fn from(err: DynamoDBPutItemError) -> Self {
        Diagnostic {
            error_type: "DynamoDBPutItem".into(),
            error_message: err.to_string(),
        }
    }
}
impl From<SdkError<PutItemError, HttpResponse>> for DynamoDBPutItemError {
    fn from(value: SdkError<PutItemError, HttpResponse>) -> Self {
        DynamoDBPutItemError { source: value }
    }
}

#[derive(Debug)]
pub struct DynamoDBGetItemError {
    source: SdkError<GetItemError, HttpResponse>,
}
impl Display for DynamoDBGetItemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "failed to get item in dynamodb: {}",
            DisplayErrorContext(&self.source)
        )
    }
}
impl Error for DynamoDBGetItemError {}
impl From<DynamoDBGetItemError> for Diagnostic {
    fn from(err: DynamoDBGetItemError) -> Self {
        Diagnostic {
            error_type: "DynamoDBGetItem".into(),
            error_message: err.to_string(),
        }
    }
}
impl From<SdkError<GetItemError, HttpResponse>> for DynamoDBGetItemError {
    fn from(value: SdkError<GetItemError, HttpResponse>) -> Self {
        DynamoDBGetItemError { source: value }
    }
}

#[derive(Debug)]
pub struct SNSCreatePlatformEndpointError {
    source: SdkError<CreatePlatformEndpointError, HttpResponse>,
}
impl Display for SNSCreatePlatformEndpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "failed to create platform endpoint: {}",
            DisplayErrorContext(&self.source)
        )
    }
}
impl Error for SNSCreatePlatformEndpointError {}
impl From<SNSCreatePlatformEndpointError> for Diagnostic {
    fn from(err: SNSCreatePlatformEndpointError) -> Self {
        Diagnostic {
            error_type: "SNSCreatePlatformEndpoint".into(),
            error_message: err.to_string(),
        }
    }
}
impl From<SdkError<CreatePlatformEndpointError, HttpResponse>> for SNSCreatePlatformEndpointError {
    fn from(value: SdkError<CreatePlatformEndpointError, HttpResponse>) -> Self {
        SNSCreatePlatformEndpointError { source: value }
    }
}

#[derive(Debug)]
pub struct SNSCreatePlatformEndpointArnNotReturnedError {}
impl Display for SNSCreatePlatformEndpointArnNotReturnedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "successfully created a platform endpoint but its arn was not returned",
        )
    }
}
impl Error for SNSCreatePlatformEndpointArnNotReturnedError {}
impl From<SNSCreatePlatformEndpointArnNotReturnedError> for Diagnostic {
    fn from(err: SNSCreatePlatformEndpointArnNotReturnedError) -> Self {
        Diagnostic {
            error_type: "SNSCreatePlatformEndpointArnNotReturnedError".into(),
            error_message: err.to_string(),
        }
    }
}

#[derive(Debug)]
pub struct SNSGetEndpointAttributesError {
    source: SdkError<GetEndpointAttributesError, HttpResponse>,
}
impl Display for SNSGetEndpointAttributesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "failed to get endpoint attributes: {}",
            DisplayErrorContext(&self.source)
        )
    }
}
impl Error for SNSGetEndpointAttributesError {}
impl From<SNSGetEndpointAttributesError> for Diagnostic {
    fn from(err: SNSGetEndpointAttributesError) -> Self {
        Diagnostic {
            error_type: "SNSGetEndpointAttributes".into(),
            error_message: err.to_string(),
        }
    }
}
impl From<SdkError<GetEndpointAttributesError, HttpResponse>> for SNSGetEndpointAttributesError {
    fn from(value: SdkError<GetEndpointAttributesError, HttpResponse>) -> Self {
        SNSGetEndpointAttributesError { source: value }
    }
}

#[derive(Debug)]
pub struct SNSEndpointAttributesNotReturnedError {}
impl Display for SNSEndpointAttributesNotReturnedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "successfully fetched endpoint attributes but the returned value was incomplete",
        )
    }
}
impl Error for SNSEndpointAttributesNotReturnedError {}
impl From<SNSEndpointAttributesNotReturnedError> for Diagnostic {
    fn from(err: SNSEndpointAttributesNotReturnedError) -> Self {
        Diagnostic {
            error_type: "SNSEndpointAttributesNotReturned".into(),
            error_message: err.to_string(),
        }
    }
}

#[derive(Debug)]
pub struct SNSSetEndpointAttributesError {
    source: SdkError<SetEndpointAttributesError, HttpResponse>,
}
impl Display for SNSSetEndpointAttributesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "failed to set endpoint attributes: {}",
            DisplayErrorContext(&self.source)
        )
    }
}
impl Error for SNSSetEndpointAttributesError {}
impl From<SNSSetEndpointAttributesError> for Diagnostic {
    fn from(err: SNSSetEndpointAttributesError) -> Self {
        Diagnostic {
            error_type: "SNSSetEndpointAttributes".into(),
            error_message: err.to_string(),
        }
    }
}
impl From<SdkError<SetEndpointAttributesError, HttpResponse>> for SNSSetEndpointAttributesError {
    fn from(value: SdkError<SetEndpointAttributesError, HttpResponse>) -> Self {
        SNSSetEndpointAttributesError { source: value }
    }
}
