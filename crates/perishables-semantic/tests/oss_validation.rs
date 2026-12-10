//! Real-world sanitized ecosystem validation gate across dbt, LookML, Cube,
//! Snowflake, Databricks, and Apache OSI v0.3 specifications.

use perishables_semantic::{
    Code, OsiCode, audit_osi, grade, read_cube_project, read_databricks_definition,
    read_definition, read_lookml_project, read_osi_yaml, read_snowflake_definition,
};

#[test]
fn jaffle_shop_dbt_manifest_map_and_array_shapes_grade_clean_and_catch_broken_refs() {
    let manifest_json = r#"{
  "semantic_models": {
    "semantic_model.jaffle_shop.orders": {
      "name": "orders",
      "measures": [
        {"name": "order_total", "label": "Order Total", "description": "Total order revenue"},
        {"name": "order_count", "label": "Order Count", "description": "Count of orders"},
        {"name": "new_customer_orders", "label": "New Customer Orders", "description": "Orders from first-time buyers"}
      ],
      "dimensions": [
        {"name": "ordered_at", "label": "Ordered At", "description": "Order timestamp"},
        {"name": "customer_id", "description": "Foreign key to customers"}
      ]
    },
    "semantic_model.jaffle_shop.customers": {
      "name": "customers",
      "measures": [
        {"name": "customer_signups", "label": "Signups", "description": "Signup count"}
      ],
      "dimensions": [
        {"name": "customer_id", "description": "Primary customer key"}
      ]
    }
  },
  "metrics": {
    "metric.jaffle_shop.revenue": {
      "name": "revenue",
      "label": "Revenue",
      "description": "Simple order revenue",
      "type": "simple",
      "type_params": {"measure": "order_total"}
    },
    "metric.jaffle_shop.avg_order_value": {
      "name": "avg_order_value",
      "label": "Average Order Value",
      "description": "Ratio of order total to count",
      "type": "ratio",
      "type_params": {
        "numerator": {"measure": "order_total"},
        "denominator": {"measure": "order_count"}
      }
    },
    "metric.jaffle_shop.cumulative_revenue": {
      "name": "cumulative_revenue",
      "label": "Cumulative Revenue",
      "description": "Rolling cumulative order revenue",
      "type": "cumulative",
      "type_params": {"cumulative_type_params": {"measure": "order_total"}}
    },
    "metric.jaffle_shop.revenue_per_order_derived": {
      "name": "revenue_per_order_derived",
      "label": "Derived Revenue Per Order",
      "description": "Derived ratio metric",
      "type": "derived",
      "type_params": {"metrics": [{"name": "revenue"}, {"name": "avg_order_value"}]}
    },
    "metric.jaffle_shop.signup_to_order_conversion": {
      "name": "signup_to_order_conversion",
      "label": "Signup Conversion",
      "description": "Conversion from signup to first order",
      "type": "conversion",
      "type_params": {
        "conversion_type_params": {
          "base_measure": {"name": "customer_signups"},
          "conversion_measure": {"name": "new_customer_orders"}
        }
      }
    }
  }
}"#;
    let map_def = read_definition(manifest_json).expect("dbt map manifest parses");
    assert!(
        grade(&map_def).is_empty(),
        "clean jaffle-shop map manifest had findings: {:?}",
        grade(&map_def)
    );

    let semantic_manifest = r#"{
  "semantic_models": [
    {
      "name": "orders",
      "measures": [{"name": "order_total", "description": "Total order revenue"}],
      "dimensions": [{"name": "customer_id", "description": "Foreign key to customers"}]
    },
    {
      "name": "customers",
      "measures": [{"name": "customer_signups", "description": "Signup count"}],
      "dimensions": [{"name": "customer_id", "description": "Customer PK"}]
    }
  ],
  "metrics": [
    {"name": "revenue", "type": "simple", "type_params": {"measure": "order_total"}},
    {
      "name": "signup_to_order_conversion",
      "type": "conversion",
      "type_params": {
        "conversion_type_params": {
          "base_measure": "customer_signups",
          "conversion_measure": "missing_measure"
        }
      }
    }
  ]
}"#;
    let broken_def = read_definition(semantic_manifest).expect("semantic manifest parses");
    let findings = grade(&broken_def);
    assert_eq!(findings.len(), 1, "got {findings:?}");
    assert_eq!(findings[0].code, Code::DanglingMetricReference);
    assert!(findings[0].detail.contains("missing_measure"));
}

#[test]
fn multi_file_native_lkml_project_grades_clean_and_catches_injected_defects() {
    let base_view = "view: base_orders {\n  dimension_group: created {\n    type: time\n    timeframes: [date, month]\n    sql: ${TABLE}.created_at ;;\n  }\n  measure: order_count {\n    type: count\n    description: \"Order count\"\n  }\n}\n";
    let orders_view = "include: \"base.view.lkml\"\nview: orders {\n  extends: [base_orders]\n  measure: total_revenue {\n    type: sum\n    sql: ${TABLE}.amount ;;\n  }\n  measure: rev_per_order {\n    type: number\n    sql: ${total_revenue} / ${order_count} ;;\n  }\n  dimension: recent_month {\n    type: string\n    sql: ${created_month} ;;\n  }\n}\n";
    let customers_view = "view: customers {\n  dimension: customer_id {\n    primary_key: yes\n    type: number\n  }\n}\n";
    let clean_model = "include: \"*.view.lkml\"\nexplore: orders {\n  join: buyer {\n    from: customers\n    sql_on: ${orders.created_date} = ${buyer.customer_id} ;;\n  }\n}\n";

    let clean = read_lookml_project(&[
        ("base.view.lkml".to_string(), base_view.to_string()),
        ("orders.view.lkml".to_string(), orders_view.to_string()),
        (
            "customers.view.lkml".to_string(),
            customers_view.to_string(),
        ),
        ("sales.model.lkml".to_string(), clean_model.to_string()),
    ])
    .expect("LookML project parses");
    assert!(
        grade(&clean).is_empty(),
        "clean .lkml project must grade clean, got {:?}",
        grade(&clean)
    );

    let broken_orders = format!(
        "{orders_view}\n"
    )
    .replace(
        "  dimension: recent_month {\n    type: string\n    sql: ${created_month} ;;\n  }",
        "  dimension: recent_month {\n    type: string\n    sql: ${customers.nonexistent_field} ;;\n  }",
    );
    let broken = read_lookml_project(&[
        ("base.view.lkml".to_string(), base_view.to_string()),
        ("orders.view.lkml".to_string(), broken_orders),
        (
            "customers.view.lkml".to_string(),
            customers_view.to_string(),
        ),
        ("sales.model.lkml".to_string(), clean_model.to_string()),
    ])
    .expect("broken LookML parses");
    let findings = grade(&broken);
    assert!(
        findings
            .iter()
            .any(|f| f.code == Code::DanglingMetricReference && f.item == "recent_month"),
        "expected dangling field ref, got {findings:?}"
    );
}

#[test]
fn multi_file_cube_yaml_and_js_project_resolves_cross_file_joins_and_views() {
    let orders_yml = "cubes:\n  - name: orders\n    measures:\n      - name: total_amount\n        type: sum\n        description: Sum of order amounts\n    dimensions:\n      - name: status\n        type: string\n        description: Order status\n    joins:\n      - name: customers\n        relationship: many_to_one\n";
    let customers_yml = "cubes:\n  - name: customers\n    dimensions:\n      - name: region\n        type: string\n        description: Customer region\n";
    let view_js = "view(\"order_summary\", {\n  cubes: [\n    { join_path: \"orders\", includes: [\"total_amount\", \"status\"] },\n    { join_path: \"orders.customers\", includes: [\"region\"] }\n  ]\n});\n";

    let clean = read_cube_project(&[
        ("model/cubes/orders.yml".to_string(), orders_yml.to_string()),
        (
            "model/cubes/customers.yml".to_string(),
            customers_yml.to_string(),
        ),
        (
            "model/views/order_summary.js".to_string(),
            view_js.to_string(),
        ),
    ])
    .expect("Cube project parses");
    assert!(
        grade(&clean).is_empty(),
        "clean multi-file Cube project must grade clean, got {:?}",
        grade(&clean)
    );

    let bad_view_js = "view(\"order_summary\", {\n  cubes: [\n    { join_path: \"orders\", includes: [\"ghost_metric\"] },\n    { join_path: \"orders.missing_cube\", includes: \"*\" }\n  ]\n});\n";
    let bad_orders_yml = format!("{orders_yml}      - name: warehouses\n");
    let broken = read_cube_project(&[
        ("model/cubes/orders.yml".to_string(), bad_orders_yml),
        (
            "model/cubes/customers.yml".to_string(),
            customers_yml.to_string(),
        ),
        (
            "model/views/order_summary.js".to_string(),
            bad_view_js.to_string(),
        ),
    ])
    .expect("broken Cube project parses");
    let findings = grade(&broken);
    assert!(
        findings
            .iter()
            .any(|f| f.code == Code::DanglingMetricReference && f.detail.contains("ghost_metric")),
        "expected dangling Cube view field, got {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|f| f.code == Code::DanglingRelationship && f.detail.contains("warehouses")),
        "expected dangling Cube join target, got {findings:?}"
    );
}

#[test]
fn snowflake_relationship_columns_and_metric_exprs_and_databricks_join_specs() {
    let clean_sf = "name: commerce\ntables:\n  - name: orders\n    description: Orders\n    facts:\n      - name: amount\n        expr: amount\n    dimensions:\n      - name: customer_id\n        expr: customer_id\n    metrics:\n      - name: gross_revenue\n        description: Total gross revenue\n        expr: SUM(orders.amount)\n  - name: customers\n    description: Customers\n    dimensions:\n      - name: id\n        expr: id\nrelationships:\n  - name: orders_to_customers\n    left_table: orders\n    right_table: customers\n    relationship_columns:\n      - left_column: customer_id\n        right_column: id\nverified_queries:\n  - name: rev_check\n    question: Gross revenue\n    sql: SELECT SUM(amount) FROM orders\n    verified_by: analyst\n    verified_at: 1760000000\n";
    let mut def = read_snowflake_definition(clean_sf).expect("clean snowflake parses");
    def.changed_at = Some(1_750_000_000);
    assert!(
        grade(&def).is_empty(),
        "clean snowflake with relationship_columns and expr must pass, got {:?}",
        grade(&def)
    );

    let bad_sf = clean_sf
        .replace("SUM(orders.amount)", "SUM(orders.missing_fact)")
        .replace("right_column: id", "right_column: missing_pk");
    let mut bad_def = read_snowflake_definition(&bad_sf).expect("broken snowflake parses");
    bad_def.changed_at = Some(1_770_000_000);
    let sf_findings = grade(&bad_def);
    assert!(
        sf_findings
            .iter()
            .any(|f| f.code == Code::DanglingMetricReference
                && f.detail.contains("orders.missing_fact")),
        "got {sf_findings:?}"
    );
    assert!(
        sf_findings
            .iter()
            .any(|f| f.code == Code::DanglingMetricReference
                && f.detail.contains("customers.missing_pk")),
        "got {sf_findings:?}"
    );
    assert!(
        sf_findings
            .iter()
            .any(|f| f.code == Code::LapsedVerifiedQuery),
        "got {sf_findings:?}"
    );

    let clean_db = r#"{
  "version": 2,
  "data_sources": {
    "tables": [
      {"identifier": "main.sales.orders", "column_configs": [{"name": "customer_id"}]},
      {"identifier": "main.sales.customers", "column_configs": [{"name": "id"}]}
    ]
  },
  "instructions": {
    "join_specs": [
      {"id": "orders_customers", "left": {"identifier": "main.sales.orders"}, "right": {"identifier": "main.sales.customers"}}
    ]
  },
  "benchmarks": {
    "questions": [{"id": "b1", "question": ["Total orders?"], "answer": [{"format": "SQL", "content": ["SELECT COUNT(*) FROM main.sales.orders"]}]}]
  }
}"#;
    let db_clean = read_databricks_definition(clean_db).expect("databricks parses");
    assert!(grade(&db_clean).is_empty(), "got {:?}", grade(&db_clean));

    let bad_db = clean_db.replace("main.sales.customers\"}}", "main.sales.ghost_dim\"}}");
    let db_broken = read_databricks_definition(&bad_db).expect("broken databricks parses");
    let db_findings = grade(&db_broken);
    assert_eq!(db_findings.len(), 1, "got {db_findings:?}");
    assert_eq!(db_findings[0].code, Code::DanglingRelationship);
}

#[test]
fn apache_osi_v03_yaml_audits_clean_and_flags_dangling_endpoint() {
    let clean_osi = "version: 0.3.0.dev0\nname: retail_orders\ndatasets:\n  - name: orders\n    primary_key: [order_id]\n    fields:\n      - name: order_id\n      - name: customer_id\n      - name: amount\n  - name: customers\n    primary_key: [customer_id]\n    fields:\n      - name: customer_id\nrelationships:\n  - name: orders_customer\n    from: orders\n    to: customers\n    from_columns: [customer_id]\n    to_columns: [customer_id]\nmetrics:\n  - name: total_amount\n    expression:\n      dialects:\n        - dialect: ANSI_SQL\n          expression: SUM(orders.amount)\n";
    let clean_model = read_osi_yaml(clean_osi).expect("OSI parses");
    assert!(
        audit_osi(&clean_model).is_empty(),
        "clean OSI model had findings: {:?}",
        audit_osi(&clean_model)
    );

    let broken_osi = clean_osi.replace("to: customers", "to: missing_dataset");
    let broken_model = read_osi_yaml(&broken_osi).expect("broken OSI parses");
    let findings = audit_osi(&broken_model);
    assert_eq!(findings.len(), 1, "got {findings:?}");
    assert_eq!(findings[0].code, OsiCode::DanglingRelationshipEndpoint);
}
