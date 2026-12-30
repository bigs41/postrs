use std::collections::HashMap;

use postrs_core::{
    ApiFolder, ApiRequest, BodyKind, Environment, HeaderEntry, HttpMethod, RequestBody, Variable,
    Workspace,
};
use postrs_load::{DataSet, DataSource, FlowStep, LoadCase, LoopMode, ProfilePreset, StepKind};
use uuid::Uuid;

fn var(key: &str, value: &str, secret: bool) -> Variable {
    Variable {
        key: key.into(),
        value: value.into(),
        secret,
    }
}

fn header(key: &str, value: &str, description: &str) -> HeaderEntry {
    HeaderEntry {
        enabled: true,
        key: key.into(),
        value: value.into(),
        description: description.into(),
    }
}

fn folder(name: &str) -> ApiFolder {
    ApiFolder {
        id: Uuid::new_v4(),
        name: name.into(),
        parent_id: None,
    }
}

fn env(name: &str, bases: &[(&str, &str)]) -> Environment {
    let mut e = Environment::new(name);
    for (k, v) in bases {
        e.variables.push(var(k, v, false));
    }
    e.variables.push(var("PB_API_TOKEN", "", true));
    e
}

pub fn request(folder: Option<Uuid>, method: HttpMethod, name: &str, path: &str) -> ApiRequest {
    let mut r = ApiRequest::new(name);
    r.folder_id = folder;
    r.method = method;
    r.path = path.into();
    r
}

pub fn workspace() -> Workspace {
    let mut ws = Workspace::new("auth-webhooks-v2");
    ws.servers.clear();
    ws.default_server.clear();
    ws.environments = vec![
        env(
            "Prod US-East",
            &[
                ("BASE_URL", "https://api.pulsebench.dev"),
                ("BASE_URL_HOOKS", "https://hooks.pulsebench.dev"),
                ("BASE_URL_AUTH", "https://auth.pulsebench.dev"),
            ],
        ),
        env(
            "STG EU-West",
            &[
                ("BASE_URL", "https://stg-api.pulsebench.dev"),
                ("BASE_URL_HOOKS", "https://stg-hooks.pulsebench.dev"),
            ],
        ),
        env("Localhost", &[("BASE_URL", "http://localhost:3333")]),
    ];
    ws.migrate_servers();
    for (s, name) in ws
        .servers
        .iter_mut()
        .zip(["Default Services", "Webhooks", "Auth"])
    {
        s.name = name.into();
    }
    ws.settings.active_environment_id = Some(ws.environments[0].id);
    ws.scratch_pad = "Auth token expires in 3600s. Use {{PB_API_TOKEN}} in header.".into();

    let hooks = folder("Webhooks v1");
    let oauth = folder("OAuth & Tokens");

    let mut dispatch = request(
        Some(hooks.id),
        HttpMethod::POST,
        "Dispatch Event",
        "/v1/webhooks/dispatch",
    );
    dispatch.headers = vec![
        header(
            "Content-Type",
            "application/json",
            "JSON payload media type",
        ),
        header(
            "Authorization",
            "Bearer {{PB_API_TOKEN}}",
            "Workspace bearer token",
        ),
        header(
            "X-Idempotency-Key",
            "evt_01J9X4K82Q9M",
            "Prevents duplicate dispatch",
        ),
        header("X-Trace-Sample", "1.0", "Full OpenTelemetry trace"),
    ];
    dispatch.body = RequestBody {
        kind: BodyKind::Json,
        content: "{\n  \"event\": \"invoice.paid\",\n  \"webhook_id\": \"wh_92f8a1c0\",\n  \"attempt\": 1,\n  \"data\": { \"invoice_id\": \"inv_2026_8841\", \"amount_cents\": 14900, \"currency\": \"USD\" }\n}".into(),
    };
    dispatch.pre_request_script = "set_header(\"X-Client\", \"pulsebench\")".into();
    dispatch.post_response_script = "test(\"Status is 200\", response.status == 200)".into();

    ws.requests = vec![
        dispatch,
        request(
            Some(hooks.id),
            HttpMethod::GET,
            "List Deliveries",
            "/v1/webhooks/deliveries",
        ),
        request(
            Some(hooks.id),
            HttpMethod::DELETE,
            "Revoke Webhook",
            "/v1/webhooks/wh_92f8a1c0",
        ),
        request(
            Some(oauth.id),
            HttpMethod::POST,
            "Issue Access Token",
            "/oauth/token",
        ),
        request(
            Some(oauth.id),
            HttpMethod::POST,
            "Introspect Token",
            "/oauth/introspect",
        ),
    ];
    ws.folders = vec![hooks, oauth];
    ws
}

pub fn step(label: &str, kind: StepKind) -> FlowStep {
    FlowStep {
        id: Uuid::new_v4(),
        enabled: true,
        kind,
        label: label.into(),
    }
}

fn api(method: HttpMethod, path: &str) -> FlowStep {
    step(
        path,
        StepKind::ApiCall {
            request: request(None, method, path, path),
        },
    )
}

pub fn dataset(columns: &[&str], rows: &[&[&str]]) -> DataSource {
    DataSource::Inline {
        rows: rows
            .iter()
            .map(|r| {
                columns
                    .iter()
                    .zip(r.iter())
                    .map(|(c, v)| (c.to_string(), v.to_string()))
                    .collect::<HashMap<_, _>>()
            })
            .collect(),
    }
}

pub fn load_cases(ws: &Workspace) -> Vec<LoadCase> {
    let ds = DataSet {
        name: "users_products.csv".into(),
        source: dataset(
            &["user_id", "product_sku", "amount_cents", "delivery_id"],
            &[
                &["usr_101", "SKU-PRO-01", "14900", "dlv_01"],
                &["usr_102", "SKU-ENT-04", "49900", "dlv_02"],
                &["usr_103", "SKU-ADD-09", "2900", "dlv_03"],
            ],
        ),
        loop_mode: LoopMode::Sequential,
    };
    let dispatch = match ws.requests.first() {
        Some(r) => {
            let mut r = r.clone();
            r.pre_request_script.clear();
            step(&r.name.clone(), StepKind::ApiCall { request: r })
        }
        None => api(HttpMethod::POST, "/v1/webhooks/dispatch"),
    };
    let looped = || {
        step(
            "Loop",
            StepKind::ForEach {
                data_set_name: ds.name.clone(),
                child_steps: vec![dispatch.clone()],
            },
        )
    };

    let mut register = api(HttpMethod::POST, "/api/app/device/register");
    register.enabled = false;

    let mut c1 = LoadCase::new("TC-01 Token + Dispatch");
    c1.folder = "Webhook & Order E2E".into();
    c1.data_sets.push(ds.clone());
    c1.steps = vec![
        api(HttpMethod::GET, "/api/app/bootstrap"),
        register,
        api(HttpMethod::POST, "/oauth/token"),
        api(HttpMethod::GET, "/v1/users/{{user_id}}"),
        looped(),
        api(HttpMethod::GET, "/v1/deliveries/{{delivery_id}}"),
        step(
            "Assert",
            StepKind::Assert {
                expr: "latency < 100ms && status == 200".into(),
            },
        ),
    ];

    let mut c2 = LoadCase::new("TC-02 Loop 3 Products");
    c2.folder = c1.folder.clone();
    c2.status_label = "LOOP".into();
    c2.data_sets.push(ds.clone());
    c2.profile.virtual_users = 200;
    c2.profile.duration_secs = 90;
    c2.steps = vec![looped()];

    let mut c3 = LoadCase::new("TC-03 Spike 500 VUs");
    c3.folder = c1.folder.clone();
    c3.profile = ProfilePreset::Spike.defaults();
    c3.steps = vec![dispatch.clone()];

    let mut c4 = LoadCase::new("TC-04 OAuth Burst");
    c4.folder = "Auth & Session Stress".into();
    c4.profile = ProfilePreset::Smoke.defaults();
    c4.steps = vec![
        api(HttpMethod::POST, "/oauth/token"),
        api(HttpMethod::POST, "/oauth/introspect"),
    ];

    vec![c1, c2, c3, c4]
}
