#[macro_use]
mod support;

use pg_query::protobuf::p_lpg_sql_stmt::Node;
use pg_query::ParserOptions;

#[test]
fn it_can_parse_a_simple_function() {
    let result = pg_query::parse_plpgsql(
        "
        CREATE OR REPLACE FUNCTION cs_fmt_browser_version(v_name varchar, v_version varchar)
        RETURNS varchar AS $$
        BEGIN
            IF v_version IS NULL THEN
                RETURN v_name;
            END IF;
            RETURN v_name || '/' || v_version;
        END; \
        $$ LANGUAGE plpgsql;
        ",
    );
    assert!(result.is_ok());
    let result = result.unwrap();
    let expected = include_str!("data/plpgsql_simple.json");
    let actual = serde_json::to_string_pretty(&result).unwrap();
    pretty_assertions::assert_eq!(expected.trim(), actual.trim());
}

#[test]
fn it_can_parse_a_query_function() {
    let result = pg_query::parse_plpgsql(
        "
        CREATE OR REPLACE FUNCTION fn(input integer) RETURNS jsonb LANGUAGE plpgsql STABLE AS
        '
        DECLARE
            result jsonb;
        BEGIN
            SELECT details FROM t INTO result WHERE col = input;
            RETURN result;
        END;
        ';
        ",
    );
    assert!(result.is_ok());
    let result = result.unwrap();
    let expected = include_str!("data/plpgsql_query.json");
    let actual = serde_json::to_string_pretty(&result).unwrap();
    pretty_assertions::assert_eq!(expected.trim(), actual.trim());
}

#[test]
fn it_can_parse_a_trigger_function() {
    let result = pg_query::parse_plpgsql(
        "
        CREATE FUNCTION set_updated_at() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF TG_OP = 'DELETE' THEN
                RETURN OLD;
            END IF;
            NEW.updated_at := now();
            RETURN NEW;
        END;
        $$;
        ",
    );
    assert!(result.is_ok());
    let result = result.unwrap();
    let expected = include_str!("data/plpgsql_trigger.json");
    let actual = serde_json::to_string_pretty(&result).unwrap();
    pretty_assertions::assert_eq!(expected.trim(), actual.trim());
}

#[test]
fn it_will_error_on_invalid_input() {
    let result = pg_query::parse_plpgsql("CREATE RANDOM ix_test ON contacts.person;");
    assert!(result.is_err());
    assert_eq!(result.err().unwrap(), pg_query::Error::Parse("syntax error at or near \"RANDOM\"".into()));
}

#[test]
fn it_can_parse_a_function_into_protobuf() {
    let result = pg_query::parse_plpgsql_protobuf(
        "
        CREATE FUNCTION add_one(i integer) RETURNS integer LANGUAGE plpgsql AS $$
        BEGIN
            RETURN i + 1;
        END;
        $$;
        ",
    )
    .unwrap();
    assert_eq!(result.functions.len(), 1);
    let function = result.functions[0].function.as_ref().unwrap();
    let body = &function.action.as_ref().unwrap().body;
    assert_eq!(body.len(), 1);
    let stmt = match &body[0].node {
        Some(Node::StmtReturn(stmt)) => stmt,
        _ => panic!("expected a RETURN statement"),
    };
    // The statement returns an expression, not a variable.
    assert_eq!(stmt.retvarno, -1);
    let expr = stmt.expr.as_ref().unwrap();
    assert_eq!(expr.query, "i + 1");
    assert_eq!(ParserOptions::from(expr.parse_mode), ParserOptions::PLPGSQL_EXPR);
}

#[test]
fn it_can_tell_return_new_from_return_old_in_protobuf() {
    let result = pg_query::parse_plpgsql_protobuf(
        "
        CREATE FUNCTION keep_old_row() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF TG_OP = 'DELETE' THEN
                RETURN OLD;
            END IF;
            RETURN NEW;
        END;
        $$;
        ",
    )
    .unwrap();
    let function = result.functions[0].function.as_ref().unwrap();
    let body = &function.action.as_ref().unwrap().body;
    let return_old = match &body[0].node {
        Some(Node::StmtIf(stmt)) => match &stmt.then_body[0].node {
            Some(Node::StmtReturn(stmt)) => stmt,
            _ => panic!("expected a RETURN statement"),
        },
        _ => panic!("expected an IF statement"),
    };
    let return_new = match &body[1].node {
        Some(Node::StmtReturn(stmt)) => stmt,
        _ => panic!("expected a RETURN statement"),
    };
    assert_ne!(function.new_varno, function.old_varno);
    assert_eq!(return_old.retvarno, function.old_varno);
    assert_eq!(return_new.retvarno, function.new_varno);
}

#[test]
fn it_gives_no_plpgsql_function_for_another_language() {
    let query = "CREATE FUNCTION one() RETURNS integer LANGUAGE sql AS 'SELECT 1'; DO $$ BEGIN PERFORM 1; END $$;";
    let result = pg_query::parse_plpgsql_protobuf(query).unwrap();
    assert_eq!(result.functions.len(), 2);
    assert!(result.functions[0].function.is_none());
    assert!(result.functions[1].function.is_some());
    let location = result.functions[1].stmt_location as usize;
    assert!(query[location..].trim_start().starts_with("DO"));
}

#[test]
fn it_will_error_on_invalid_input_with_protobuf() {
    let result = pg_query::parse_plpgsql_protobuf("CREATE RANDOM ix_test ON contacts.person;");
    assert!(result.is_err());
    assert_eq!(result.err().unwrap(), pg_query::Error::Parse("syntax error at or near \"RANDOM\"".into()));
}
