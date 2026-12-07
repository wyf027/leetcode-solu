use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};

use crate::{
    AppState,
    api::ApiError,
    auth::{hash_password, normalize_phone},
};

struct Template {
    key: &'static str,
    name: &'static str,
    category: usize,
    fields: &'static [(&'static str, &'static str, &'static str, bool)],
    nodes: &'static [&'static str],
}

const TEMPLATES: [Template; 19] = [
    Template {
        key: "contract",
        name: "合同审批",
        category: 0,
        fields: &[
            ("amount", "申请金额", "money", true),
            ("evidence", "业务附件", "attachment", true),
        ],
        nodes: &["业务审批", "负责人审批", "复核"],
    },
    Template {
        key: "project-seal",
        name: "项目用印",
        category: 0,
        fields: &[("evidence", "业务附件", "attachment", true)],
        nodes: &["用印审批"],
    },
    Template {
        key: "expense",
        name: "费用报销",
        category: 0,
        fields: &[
            ("amount", "报销金额", "money", true),
            ("details", "报销明细", "textarea", true),
        ],
        nodes: &["费用审批", "财务复核"],
    },
    Template {
        key: "onboarding",
        name: "入职",
        category: 1,
        fields: &[
            ("employee", "拟入职人员", "text", false),
            ("job", "拟任岗位", "text", false),
            ("start", "预计入职时间", "date", false),
        ],
        nodes: &[],
    },
    Template {
        key: "offboarding",
        name: "离职",
        category: 1,
        fields: &[
            ("employee", "离职人员", "text", false),
            ("end", "预计离职时间", "date", false),
            ("handover", "工作交接安排", "textarea", false),
        ],
        nodes: &[],
    },
    Template {
        key: "probation",
        name: "转正",
        category: 1,
        fields: &[
            ("employee", "转正人员", "text", false),
            ("effective", "拟转正时间", "date", false),
            ("review", "试用期表现", "textarea", false),
        ],
        nodes: &[],
    },
    Template {
        key: "transfer",
        name: "调动",
        category: 1,
        fields: &[
            ("employee", "调动人员", "text", false),
            ("previous", "原岗位", "text", false),
            ("job", "拟调入岗位", "text", false),
            ("effective", "调动生效时间", "date", false),
        ],
        nodes: &[],
    },
    Template {
        key: "renewal",
        name: "合同续签",
        category: 1,
        fields: &[
            ("employee", "续签人员", "text", false),
            ("number", "原合同编号", "text", false),
            ("term", "拟续签期限", "text", false),
        ],
        nodes: &[],
    },
    Template {
        key: "blacklist",
        name: "黑名单",
        category: 1,
        fields: &[
            ("employee", "涉及人员", "text", false),
            ("reason", "列入原因", "textarea", false),
            ("evidence", "事实依据", "textarea", false),
        ],
        nodes: &[],
    },
    Template {
        key: "partnership-simple",
        name: "合伙企业简易审批",
        category: 2,
        fields: &[
            ("subject", "事项类型", "text", true),
            ("details", "说明", "textarea", true),
            ("evidence", "附件", "attachment", true),
        ],
        nodes: &["产业合作方", "普通合伙人"],
    },
    Template {
        key: "partnership-meeting",
        name: "合伙人会议审批",
        category: 2,
        fields: &[
            ("subject", "事项类型", "text", true),
            ("resolution", "决议草案", "text", true),
            ("evidence", "附件", "attachment", true),
        ],
        nodes: &[
            "普通合伙人",
            "受托人",
            "产业合作方",
            "产业合作方确认",
            "普通合伙人",
        ],
    },
    Template {
        key: "shareholders",
        name: "股东会审批",
        category: 2,
        fields: &[
            ("subject", "事项类型", "text", true),
            ("resolution", "决议草案", "text", true),
            ("evidence", "附件", "attachment", true),
        ],
        nodes: &["董事甲", "董事乙", "董事丙", "股东甲", "股东乙"],
    },
    Template {
        key: "board",
        name: "董事会审批",
        category: 2,
        fields: &[
            ("subject", "事项类型", "text", true),
            ("plan", "方案文本", "textarea", true),
            ("evidence", "附件", "attachment", true),
        ],
        nodes: &["董事甲", "董事乙", "董事丙"],
    },
    Template {
        key: "major-matter",
        name: "重大事项上报",
        category: 2,
        fields: &[
            ("details", "事项说明", "textarea", true),
            ("plan", "方案文本", "textarea", true),
            ("evidence", "附件", "attachment", true),
        ],
        nodes: &[
            "业务公司总经理",
            "业务公司执行董事",
            "持股公司总经理",
            "董事甲",
            "董事乙",
            "董事丙",
        ],
    },
    Template {
        key: "business-matter",
        name: "经营事项（非付款）",
        category: 2,
        fields: &[
            ("details", "说明", "textarea", true),
            ("evidence", "附件", "attachment", true),
        ],
        nodes: &["业务公司总经理", "业务公司执行董事", "持股公司总经理"],
    },
    Template {
        key: "payment",
        name: "经营事项（付款）",
        category: 2,
        fields: &[
            ("payee", "收款方名称", "text", true),
            ("bank", "开户行", "text", false),
            ("account", "账号", "text", false),
            ("amount", "付款金额", "money", true),
            ("reason", "付款事由", "textarea", false),
            ("contract", "合同编号", "text", false),
        ],
        nodes: &["业务公司总经理", "业务公司执行董事", "持股公司总经理"],
    },
    Template {
        key: "license-seal",
        name: "证照章使用",
        category: 2,
        fields: &[
            ("copies", "份数", "number", true),
            ("sealType", "印章类型", "text", true),
            ("reason", "用印事由", "textarea", true),
            ("company", "文件所属公司", "select", true),
        ],
        nodes: &[
            "业务公司总经理",
            "业务公司执行董事",
            "持股公司总经理",
            "证照章管理人",
        ],
    },
    Template {
        key: "business-model",
        name: "业务模式审批",
        category: 2,
        fields: &[
            ("details", "模式说明", "textarea", true),
            ("contract", "合同模板", "text", true),
            ("evidence", "附件", "attachment", true),
        ],
        nodes: &[
            "持股公司总经理",
            "董事甲",
            "董事乙",
            "董事丙",
            "股东甲",
            "股东乙",
        ],
    },
    Template {
        key: "related-transaction",
        name: "关联交易审批",
        category: 2,
        fields: &[
            ("counterparty", "交易对方", "text", true),
            ("relationship", "关联关系", "text", true),
            ("details", "交易内容", "text", true),
            ("amount", "金额", "money", true),
            ("basis", "公允性依据", "textarea", true),
        ],
        nodes: &["所属公司总经理", "董事甲", "董事乙", "董事丙"],
    },
];

fn title_label(key: &str) -> &str {
    match key {
        "partnership-simple" | "partnership-meeting" => "提案标题",
        "shareholders" | "board" => "议案名称",
        "major-matter" | "business-matter" => "事项名称",
        "license-seal" => "文件名称",
        "business-model" => "业务模式名称",
        _ => "申请标题",
    }
}

fn template_definition(template: &Template, enabled: bool) -> (Value, Value, Value) {
    let mut fields =
        vec![json!({"id":"title","label":title_label(template.key),"type":"text","required":true})];
    fields.extend(template.fields.iter().map(|(id, label, kind, required)| {
        let mut field = json!({"id":id,"label":label,"type":kind,"required":required});
        if *id == "company" {
            field["options"] = json!(["业务公司", "持股公司"]);
        }
        field
    }));
    let approvers: &[&str] = match template.key {
        "contract" => &["bj-zhouning", "bj-linyuan", "bj-lucheng"],
        "project-seal" => &["bj-linyuan"],
        "expense" => &["bj-lucheng", "bj-linyuan"],
        "payment" => &["bj-linyuan", "bj-zhouning", "bj-lucheng"],
        _ => &[],
    };
    let mut nodes: Vec<Value> = template.nodes.iter().enumerate().map(|(index,label)| {
        let approver_id = if enabled { approvers.get(index).copied().unwrap_or("") } else { "" };
        json!({"id":format!("step-{}",index+1),"type":"approval","label":label,"approverId":approver_id})
    }).collect();
    if template.key == "license-seal" {
        let default: Vec<_> = nodes.drain(..2).collect();
        nodes.insert(0,json!({"id":"company-branch","type":"condition","label":"文件所属公司","fieldId":"company","operator":"eq",
            "value":"持股公司","yes":[],"no":default}));
    }
    let category = ["日常业务", "人事", "公司治理与经营"][template.category];
    let definition = json!({"fields":fields,"nodes":nodes,"key":template.key,"name":template.name,"category":category,"description":""});
    (json!(fields), json!(nodes), definition)
}

pub(crate) async fn ensure_templates(pool: &PgPool, demo: bool) -> Result<(), ApiError> {
    let customers: Vec<String> = sqlx::query_scalar("SELECT id FROM customers")
        .fetch_all(pool)
        .await?;
    let mut tx = pool.begin().await?;
    for customer in customers {
        for template in &TEMPLATES {
            let enabled = demo
                && customer == "beijing"
                && matches!(
                    template.key,
                    "contract" | "project-seal" | "expense" | "payment"
                );
            let (fields, nodes, definition) = template_definition(template, enabled);
            let inserted = sqlx::query(
                "INSERT INTO flows(customer_id,id,key,name,category,enabled,public,version,preset,fields,nodes)
                 VALUES($1,$2,$2,$3,$4,$5,$5,$6,true,$7,$8) ON CONFLICT DO NOTHING",
            ).bind(&customer).bind(template.key).bind(template.name).bind(definition["category"].as_str())
                .bind(enabled).bind(i32::from(enabled)).bind(fields).bind(nodes).execute(&mut *tx).await?.rows_affected();
            if enabled && inserted == 1 {
                sqlx::query("INSERT INTO flow_versions(customer_id,flow_id,version,definition) VALUES($1,$2,1,$3)")
                    .bind(&customer).bind(template.key).bind(definition).execute(&mut *tx).await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn add_demo_users(state: &AppState) -> Result<(), ApiError> {
    let mut tx = state.pool.begin().await?;
    sqlx::query("INSERT INTO customers(id,name) VALUES ('beijing','中信北京'),('shanghai','中信上海') ON CONFLICT DO NOTHING")
        .execute(&mut *tx).await?;
    let shared_password = match std::env::var("OAI_DEMO_PASSWORD") {
        Ok(password) => hash_password(password).await?,
        Err(_) => state.dummy_password.clone(),
    };
    for (id, customer, username, name, phone, role) in [
        (
            "hq-admin",
            None,
            "admin",
            "总部管理员",
            "19900001001",
            "hq_admin",
        ),
        (
            "bj-linyuan",
            Some("beijing"),
            "bj.linyuan",
            "林予安",
            "19900001002",
            "customer_admin",
        ),
        (
            "bj-lucheng",
            Some("beijing"),
            "bj.lucheng",
            "陆承",
            "19900001003",
            "employee",
        ),
        (
            "bj-zhouning",
            Some("beijing"),
            "bj.zhouning",
            "周宁",
            "19900001004",
            "employee",
        ),
        (
            "sh-admin",
            Some("shanghai"),
            "sh.admin",
            "上海客户管理员",
            "19900001005",
            "customer_admin",
        ),
    ] {
        sqlx::query("INSERT INTO users(id,customer_id,username,name,phone,password_hash,role,seal_text,must_change_password)
             VALUES($1,$2,$3,$4,$5,$6,$7,$3,false) ON CONFLICT(id) DO NOTHING")
            .bind(id).bind(customer).bind(username).bind(name).bind(phone).bind(&shared_password).bind(role)
            .execute(&mut *tx).await?;
    }
    add_demo_role(
        &mut tx,
        "projects-member",
        "项目协作",
        &[
            "projects",
            "knowledge_read",
            "knowledge_write",
            "disclosure_read",
        ],
        &["bj-lucheng", "bj-zhouning"],
    )
    .await?;
    add_demo_role(
        &mut tx,
        "company-manager",
        "企业协作",
        &[
            "knowledge_read",
            "knowledge_write",
            "disclosure_write",
            "disclosure_read",
            "audit_read",
        ],
        &["bj-linyuan"],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn add_demo_role(
    connection: &mut PgConnection,
    role_id: &str,
    name: &str,
    permissions: &[&str],
    users: &[&str],
) -> Result<(), ApiError> {
    let inserted = sqlx::query("INSERT INTO roles(customer_id,id,name,permissions) VALUES('beijing',$1,$2,$3) ON CONFLICT(id,customer_id) DO NOTHING")
        .bind(role_id).bind(name).bind(permissions).execute(&mut *connection).await?.rows_affected();
    if inserted == 1 {
        sqlx::query("INSERT INTO user_roles(customer_id,user_id,role_id) SELECT 'beijing',unnest($1::text[]),$2 ON CONFLICT DO NOTHING")
            .bind(users).bind(role_id).execute(connection).await?;
    }
    Ok(())
}

pub(crate) async fn run(state: &AppState) -> Result<(), ApiError> {
    if state.demo {
        add_demo_users(state).await?;
    } else if let (Ok(username), Ok(phone), Ok(password)) = (
        std::env::var("OAI_ADMIN_USERNAME"),
        std::env::var("OAI_ADMIN_PHONE"),
        std::env::var("OAI_ADMIN_PASSWORD"),
    ) {
        let already_configured: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE role='hq_admin')")
                .fetch_one(&state.pool)
                .await?;
        if !already_configured {
            let phone = normalize_phone(&phone)?;
            let password_hash = hash_password(password).await?;
            sqlx::query("INSERT INTO users(id,username,name,phone,password_hash,role,seal_text,must_change_password)
                VALUES($1,$2,'总部管理员',$3,$4,'hq_admin',$2,true)")
                .bind(crate::api::id()).bind(username).bind(phone).bind(password_hash).execute(&state.pool).await?;
        }
    }
    ensure_templates(&state.pool, state.demo).await?;
    Ok(())
}
