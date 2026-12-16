//! Keyword case (ABAP-CASE-001): every keyword of a recognized statement is
//! upper-cased, wherever it stands. Each case is written in lower case and
//! must format to the expected text without W003 (statement recognized).
//! The list grew from comparing origami with ABAP Cleaner on the test corpus
//! (scripts/abap-cleaner-compare/keywords.py). The cases are written in the
//! compact style, so their line breaks do not depend on the style rules.

use origami_core::{Case, Code, LanguageHint, Options, Style, format};

fn check(cases: &[(&str, &str)]) {
    check_style(Style::Compact, "t.prog.abap", cases);
}

fn check_style(style: Style, path: &str, cases: &[(&str, &str)]) {
    let hint = LanguageHint::Path(path.into());
    let mut opts = Options::default();
    opts.lang.style = style;
    for (input, expected) in cases {
        for src in [input, expected] {
            let r = format(src.as_bytes(), &hint, &opts);
            assert!(!r.has(Code::W003), "not recognized: {src}");
            let out = String::from_utf8(r.output.expect("output")).unwrap();
            assert_eq!(&out, expected, "input: {src}");
        }
    }
}

#[test]
fn rap_derived_types() {
    check(&[
        (
            r#"data failed type response for failed early zi_travel.
"#,
            r#"DATA failed TYPE RESPONSE FOR FAILED EARLY zi_travel.
"#,
        ),
        (
            r#"data mapped type response for mapped late zi_travel.
"#,
            r#"DATA mapped TYPE RESPONSE FOR MAPPED LATE zi_travel.
"#,
        ),
        (
            r#"types tt_create type table for create zi_travel\_booking.
"#,
            r#"TYPES tt_create TYPE TABLE FOR CREATE zi_travel\_booking.
"#,
        ),
        (
            r#"data keys type table for read import zi_travel.
"#,
            r#"DATA keys TYPE TABLE FOR READ IMPORT zi_travel.
"#,
        ),
        (
            r#"data result type table for read result zi_travel.
"#,
            r#"DATA result TYPE TABLE FOR READ RESULT zi_travel.
"#,
        ),
        (
            r#"data link type table for read link zi_travel\_booking.
"#,
            r#"DATA link TYPE TABLE FOR READ LINK zi_travel\_booking.
"#,
        ),
        (
            r#"data act type table for action import zi_travel~accept.
"#,
            r#"DATA act TYPE TABLE FOR ACTION IMPORT zi_travel~accept.
"#,
        ),
        (
            r#"data val type table for validation zi_travel~check.
"#,
            r#"DATA val TYPE TABLE FOR VALIDATION zi_travel~check.
"#,
        ),
        (
            r#"data feat type table for instance features result zi_travel.
"#,
            r#"DATA feat TYPE TABLE FOR INSTANCE FEATURES RESULT zi_travel.
"#,
        ),
        (
            r#"data perm type structure for permissions request zi_travel.
"#,
            r#"DATA perm TYPE STRUCTURE FOR PERMISSIONS REQUEST zi_travel.
"#,
        ),
        (
            r#"data upd type table for update zi_travel.
"#,
            r#"DATA upd TYPE TABLE FOR UPDATE zi_travel.
"#,
        ),
        (
            r#"data: failed type response for failed zi_travel, reported type response for reported zi_travel.
"#,
            r#"DATA: failed TYPE RESPONSE FOR FAILED zi_travel, reported TYPE RESPONSE FOR REPORTED zi_travel.
"#,
        ),
        (
            r#"methods m importing keys type table for update zi_travel.
"#,
            r#"METHODS m IMPORTING keys TYPE TABLE FOR UPDATE zi_travel.
"#,
        ),
    ]);
}

/// RAP handler parameters in both styles; the aligned signature table once
/// left them in lower case.
#[test]
fn rap_handler_parameters() {
    let input = r#"class lhc definition inheriting from cl_abap_behavior_handler.
  private section.
    methods auth for instance authorization
      importing keys request requested for measure result result.
    methods glob for global authorization
      importing request requested for measure result result.
    methods accept for modify importing keys for action measure~accept result result.
    methods cba for read importing keys_rba for read measure\_items full requested result result link links.
endclass.
"#;
    let expected = r#"CLASS lhc DEFINITION INHERITING FROM cl_abap_behavior_handler.
  PRIVATE SECTION.
    METHODS auth FOR INSTANCE AUTHORIZATION IMPORTING keys REQUEST requested FOR measure RESULT result.
    METHODS glob FOR GLOBAL AUTHORIZATION IMPORTING REQUEST requested FOR measure RESULT result.
    METHODS accept FOR MODIFY IMPORTING keys FOR ACTION measure~accept RESULT result.
    METHODS cba FOR READ IMPORTING keys_rba FOR READ measure\_items FULL requested RESULT result LINK links.
ENDCLASS.
"#;
    check_style(Style::Compact, "lhc.clas.abap", &[(input, expected)]);
    // Aligned: the signature is a table below the name (ABAP-METHODS-001).
    let aligned = r#"CLASS lhc DEFINITION INHERITING FROM cl_abap_behavior_handler.
  PRIVATE SECTION.
    METHODS auth FOR INSTANCE AUTHORIZATION
      IMPORTING keys REQUEST requested FOR measure
      RESULT    result.

    METHODS glob FOR GLOBAL AUTHORIZATION
      IMPORTING REQUEST requested FOR measure
      RESULT    result.

    METHODS accept FOR MODIFY
      IMPORTING keys FOR ACTION measure~accept
      RESULT    result.

    METHODS cba FOR READ
      IMPORTING keys_rba FOR READ measure\_items FULL requested
      RESULT    result
      LINK      links.
ENDCLASS.
"#;
    check_style(Style::Aligned, "lhc.clas.abap", &[(input, aligned)]);
}

#[test]
fn inline_field_symbols() {
    check(&[
        (
            r#"loop at itab assigning field-symbol(<ls>).
endloop.
"#,
            r#"LOOP AT itab ASSIGNING FIELD-SYMBOL(<ls>).
ENDLOOP.
"#,
        ),
        (
            r#"read table itab assigning field-symbol(<ls>) index 1.
"#,
            r#"READ TABLE itab ASSIGNING FIELD-SYMBOL(<ls>) INDEX 1.
"#,
        ),
        (
            r#"assign itab[ 1 ] to field-symbol(<ls>).
"#,
            r#"ASSIGN itab[ 1 ] TO FIELD-SYMBOL(<ls>).
"#,
        ),
        (
            r#"insert value #( ) into table itab assigning field-symbol(<ls>).
"#,
            r#"INSERT VALUE #( ) INTO TABLE itab ASSIGNING FIELD-SYMBOL(<ls>).
"#,
        ),
        (
            r#"append initial line to itab assigning field-symbol(<ls>).
"#,
            r#"APPEND INITIAL LINE TO itab ASSIGNING FIELD-SYMBOL(<ls>).
"#,
        ),
    ]);
}

#[test]
fn others() {
    check(&[
        (
            r#"case x.
  when 1.
  when others.
endcase.
"#,
            r#"CASE x.
  WHEN 1.
  WHEN OTHERS.
ENDCASE.
"#,
        ),
        (
            r#"call function 'Z' exceptions not_found = 1 others = 2.
"#,
            r#"CALL FUNCTION 'Z' EXCEPTIONS not_found = 1 OTHERS = 2.
"#,
        ),
        (
            r#"lo->m( exceptions others = 1 ).
"#,
            r#"lo->m( EXCEPTIONS OTHERS = 1 ).
"#,
        ),
    ]);
}

#[test]
fn expressions() {
    check(&[
        (
            r#"cl_abap_unit_assert=>assert_true( xsdbool( lo is instance of zcl_x ) ).
"#,
            r#"cl_abap_unit_assert=>assert_true( xsdbool( lo IS INSTANCE OF zcl_x ) ).
"#,
        ),
        (
            r#"x = xsdbool( a is initial and b between 1 and 5 ).
"#,
            r#"x = xsdbool( a IS INITIAL AND b BETWEEN 1 AND 5 ).
"#,
        ),
        (
            r#"x = xsdbool( a is not initial or b is bound ).
"#,
            r#"x = xsdbool( a IS NOT INITIAL OR b IS BOUND ).
"#,
        ),
        (
            r#"x = itab[ key primary_key components id = 1 ]-name.
"#,
            r#"x = itab[ KEY primary_key COMPONENTS id = 1 ]-name.
"#,
        ),
        (
            r#"x = itab[ key sk id = 1 ]-name.
"#,
            r#"x = itab[ KEY sk id = 1 ]-name.
"#,
        ),
        (
            r#"x = cond #( when a = 1 then 2 else 3 ).
"#,
            r#"x = COND #( WHEN a = 1 THEN 2 ELSE 3 ).
"#,
        ),
        (
            r#"x = value #( for wa in itab where ( a = 1 ) ( wa ) ).
"#,
            r#"x = VALUE #( FOR wa IN itab WHERE ( a = 1 ) ( wa ) ).
"#,
        ),
        (
            r#"data(x) = reduce i( init s = 0 for wa in itab next s = s + wa ).
"#,
            r#"DATA(x) = REDUCE i( INIT s = 0 FOR wa IN itab NEXT s = s + wa ).
"#,
        ),
        (
            r#"x = reduce string( init t = `` for w in itab next t = cond #( when w = 1 then `a` else `b` ) ).
"#,
            r#"x = REDUCE string( INIT t = `` FOR w IN itab NEXT t = COND #( WHEN w = 1 THEN `a` ELSE `b` ) ).
"#,
        ),
        (
            r#"x = corresponding #( y mapping a = b except c ).
"#,
            r#"x = CORRESPONDING #( y MAPPING a = b EXCEPT c ).
"#,
        ),
        (
            r#"x = cast zcl_x( y ).
"#,
            r#"x = CAST zcl_x( y ).
"#,
        ),
        (
            r#"x = conv string( y ).
"#,
            r#"x = CONV string( y ).
"#,
        ),
        (
            r#"x = |{ ts timestamp = iso }|.
"#,
            r#"x = |{ ts TIMESTAMP = ISO }|.
"#,
        ),
        (
            r#"x = |a{ lv_d date = user } { lv_n width = 10 align = right pad = '0' }b|.
"#,
            r#"x = |a{ lv_d DATE = USER } { lv_n WIDTH = 10 ALIGN = RIGHT PAD = '0' }b|.
"#,
        ),
        (
            r#"x = |{ lv_x alpha = out case = upper }|.
"#,
            r#"x = |{ lv_x ALPHA = OUT CASE = UPPER }|.
"#,
        ),
    ]);
}

#[test]
fn classic_statements() {
    check(&[
        (
            r#"message e001(zmsg) with a b into data(lv_msg).
"#,
            r#"MESSAGE e001(zmsg) WITH a b INTO DATA(lv_msg).
"#,
        ),
        (
            r#"message id sy-msgid type sy-msgty number sy-msgno with sy-msgv1.
"#,
            r#"MESSAGE ID sy-msgid TYPE sy-msgty NUMBER sy-msgno WITH sy-msgv1.
"#,
        ),
        (
            r#"message lv_text type 'S' display like 'E'.
"#,
            r#"MESSAGE lv_text TYPE 'S' DISPLAY LIKE 'E'.
"#,
        ),
        (
            r#"message text-001 type 'I'.
"#,
            r#"MESSAGE TEXT-001 TYPE 'I'.
"#,
        ),
        (
            r#"message e001(zmsg) raising not_found.
"#,
            r#"MESSAGE e001(zmsg) RAISING not_found.
"#,
        ),
        (
            r#"read table itab with key id = 1 transporting no fields.
"#,
            r#"READ TABLE itab WITH KEY id = 1 TRANSPORTING NO FIELDS.
"#,
        ),
        (
            r#"data:lv_a type i.
"#,
            r#"DATA:lv_a TYPE i.
"#,
        ),
        (
            r#"condense lv_s no-gaps.
"#,
            r#"CONDENSE lv_s NO-GAPS.
"#,
        ),
        (
            r#"loop at screen.
endloop.
"#,
            r#"LOOP AT SCREEN.
ENDLOOP.
"#,
        ),
        (
            r#"select count( * ) from sflight into @data(n).
"#,
            r#"SELECT COUNT( * ) FROM sflight INTO @DATA(n).
"#,
        ),
        (
            r#"select carrid, cast( fltime as char( 6 ) ) as t from spfli into table @data(t).
"#,
            r#"SELECT carrid,
       CAST( fltime AS CHAR( 6 ) ) AS t
    FROM spfli
    INTO TABLE @DATA(t).
"#,
        ),
        (
            r#"select carrid, max( price ) as max_price from sflight group by carrid into table @data(t).
"#,
            r#"SELECT carrid,
       MAX( price ) AS max_price
    FROM sflight
    GROUP BY carrid
    INTO TABLE @DATA(t).
"#,
        ),
        (
            r#"select single @abap_true from sflight where exists ( select carrid from scarr where carrid = @lv_c ) into @data(ok).
"#,
            r#"SELECT SINGLE @abap_true FROM sflight WHERE EXISTS ( SELECT carrid FROM scarr WHERE carrid = @lv_c ) INTO @DATA(ok).
"#,
        ),
        (
            r#"select carrid, case when price > 100 then @abap_true else @abap_false end as high from sflight into table @data(t).
"#,
            r#"SELECT carrid,
       CASE WHEN price > 100 THEN @abap_true ELSE @abap_false END AS high
    FROM sflight
    INTO TABLE @DATA(t).
"#,
        ),
        (
            r#"select a~carrid from scarr as a inner join spfli as b on a~carrid = b~carrid into table @data(t).
"#,
            r#"SELECT a~carrid FROM scarr AS a INNER JOIN spfli AS b ON a~carrid = b~carrid INTO TABLE @DATA(t).
"#,
        ),
        (
            r#"insert lines of itab into table itab2.
"#,
            r#"INSERT LINES OF itab INTO TABLE itab2.
"#,
        ),
        (
            r#"insert zdb from table itab accepting duplicate keys.
"#,
            r#"INSERT zdb FROM TABLE itab ACCEPTING DUPLICATE KEYS.
"#,
        ),
        (
            r#"concatenate a b into c separated by space respecting blanks.
"#,
            r#"CONCATENATE a b INTO c SEPARATED BY space RESPECTING BLANKS.
"#,
        ),
        (
            r#"write / lv_x color col_negative.
"#,
            r#"WRITE / lv_x COLOR COL_NEGATIVE.
"#,
        ),
        (
            r#"types ty_t type sorted table of ty with unique key id.
"#,
            r#"TYPES ty_t TYPE SORTED TABLE OF ty WITH UNIQUE KEY id.
"#,
        ),
        (
            r#"types: begin of enum t_enum,
         a,
         b,
       end of enum t_enum.
"#,
            r#"TYPES: BEGIN OF ENUM t_enum,
         a,
         b,
       END OF ENUM t_enum.
"#,
        ),
        (
            r#"types: begin of ty_s.
  include type zs_x as x renaming with suffix _x.
types end of ty_s.
"#,
            r#"TYPES: BEGIN OF ty_s.
  INCLUDE TYPE zs_x AS x RENAMING WITH SUFFIX _x.
TYPES END OF ty_s.
"#,
        ),
    ]);
}

#[test]
fn more_statements() {
    check(&[
        (
            r#"commit work and wait.
"#,
            r#"COMMIT WORK AND WAIT.
"#,
        ),
        (
            r#"try.
    do( ).
  cleanup into data(lx).
endtry.
"#,
            r#"TRY.
    do( ).
  CLEANUP INTO DATA(lx).
ENDTRY.
"#,
        ),
        (
            r#"modify screen.
"#,
            r#"MODIFY SCREEN.
"#,
        ),
        (
            r#"read table itab into wa where a is initial.
"#,
            r#"READ TABLE itab INTO wa WHERE a IS INITIAL.
"#,
        ),
        (
            r#"events changed exporting value(ev_id) type i optional.
"#,
            r#"EVENTS changed EXPORTING VALUE(ev_id) TYPE i OPTIONAL.
"#,
        ),
        (
            r#"raise exception type zcx_x message id 'Z' type 'E' number '001' with a.
"#,
            r#"RAISE EXCEPTION TYPE zcx_x MESSAGE ID 'Z' TYPE 'E' NUMBER '001' WITH a.
"#,
        ),
        (
            r#"free memory id 'ABCD'.
"#,
            r#"FREE MEMORY ID 'ABCD'.
"#,
        ),
        (
            r#"call transformation id source data = ls_d result json lo_writer.
"#,
            r#"CALL TRANSFORMATION id SOURCE data = ls_d RESULT JSON lo_writer.
"#,
        ),
        (
            r#"create object lo_cut for testing.
"#,
            r#"CREATE OBJECT lo_cut FOR TESTING.
"#,
        ),
        (
            r#"class zbp_travel definition public abstract final for behavior of zi_travel.
endclass.
"#,
            r#"CLASS zbp_travel DEFINITION PUBLIC ABSTRACT FINAL FOR BEHAVIOR OF zi_travel.
ENDCLASS.
"#,
        ),
        (
            r#"data itab type standard table of i with empty key with non-unique sorted key sk components table_line.
"#,
            r#"DATA itab TYPE STANDARD TABLE OF i WITH EMPTY KEY WITH NON-UNIQUE SORTED KEY sk COMPONENTS table_line.
"#,
        ),
        (
            r#"types tt_ref type table of ref to i.
"#,
            r#"TYPES tt_ref TYPE TABLE OF REF TO i.
"#,
        ),
        (
            r#"types: begin of enum t_e base type i,
         a value is initial,
       end of enum t_e.
"#,
            r#"TYPES: BEGIN OF ENUM t_e BASE TYPE i,
         a VALUE IS INITIAL,
       END OF ENUM t_e.
"#,
        ),
        (
            r#"data req type request for change zi_travel.
"#,
            r#"DATA req TYPE REQUEST FOR CHANGE zi_travel.
"#,
        ),
        (
            r#"x = corresponding #( keys mapping from entity ).
"#,
            r#"x = CORRESPONDING #( keys MAPPING FROM ENTITY ).
"#,
        ),
        (
            r#"x = corresponding #( keys mapping to entity using control ).
"#,
            r#"x = CORRESPONDING #( keys MAPPING TO ENTITY USING CONTROL ).
"#,
        ),
        (
            r#"x = value #( for wa in itab from 2 to 5 ( wa ) ).
"#,
            r#"x = VALUE #( FOR wa IN itab FROM 2 TO 5 ( wa ) ).
"#,
        ),
        (
            r#"create object lo exceptions not_found = 1 others = 2.
"#,
            r#"CREATE OBJECT lo EXCEPTIONS not_found = 1 OTHERS = 2.
"#,
        ),
        (
            r#"methods m importing a type i optional b type i optional preferred parameter a.
"#,
            r#"METHODS m IMPORTING a TYPE i OPTIONAL b TYPE i OPTIONAL PREFERRED PARAMETER a.
"#,
        ),
        (
            r#"at selection-screen output.
"#,
            r#"AT SELECTION-SCREEN OUTPUT.
"#,
        ),
        (
            r#"x = cond #( when ( a <> 0 and b is initial ) or c = 1 then 1 else 2 ).
"#,
            r#"x = COND #( WHEN ( a <> 0 AND b IS INITIAL ) OR c = 1 THEN 1 ELSE 2 ).
"#,
        ),
        (
            r#"x = value #( ( id = 1 val = key ) ( id = 2 val = from ) ).
"#,
            r#"x = VALUE #( ( id = 1 val = key ) ( id = 2 val = from ) ).
"#,
        ),
        (
            r#"select count(*) from cross into @data(n).
"#,
            r#"SELECT COUNT(*) FROM cross INTO @DATA(n).
"#,
        ),
        (
            r#"selection-screen begin of block b01 with frame title text-b01.
"#,
            r#"SELECTION-SCREEN BEGIN OF BLOCK b01 WITH FRAME TITLE text-b01.
"#,
        ),
        (
            r#"x = value #( for groups group of wa in itab group by wa-a ( lines of value #( for m in group group ( m ) ) ) ).
"#,
            r#"x = VALUE #( FOR GROUPS group OF wa IN itab GROUP BY wa-a ( LINES OF VALUE #( FOR m IN GROUP group ( m ) ) ) ).
"#,
        ),
    ]);
}

#[test]
fn rarer_statements() {
    check(&[
        (
            r#"catch system-exceptions arithmetic_errors = 4 others = 8.
  lv_x = 1 / 0.
endcatch.
"#,
            r#"CATCH SYSTEM-EXCEPTIONS arithmetic_errors = 4 OTHERS = 8.
  lv_x = 1 / 0.
ENDCATCH.
"#,
        ),
        (
            r#"selection-screen skip.
"#,
            r#"SELECTION-SCREEN SKIP.
"#,
        ),
        (
            r#"selection-screen uline.
"#,
            r#"SELECTION-SCREEN ULINE.
"#,
        ),
        (
            r#"interfaces zif_x partially implemented.
"#,
            r#"INTERFACES zif_x PARTIALLY IMPLEMENTED.
"#,
        ),
        (
            r#"submit zprog with p_a eq p_a with s_b between 1 and 5 and return.
"#,
            r#"SUBMIT zprog WITH p_a EQ p_a WITH s_b BETWEEN 1 AND 5 AND RETURN.
"#,
        ),
        (
            r#"describe field <item> into td.
"#,
            r#"DESCRIBE FIELD <item> INTO td.
"#,
        ),
        (
            r#"select a from t into table @data(r) indicators null structure nulls.
"#,
            r#"SELECT a FROM t INTO TABLE @DATA(r) INDICATORS NULL STRUCTURE nulls.
"#,
        ),
        (
            r#"raise exception type zcx_x using message.
"#,
            r#"RAISE EXCEPTION TYPE zcx_x USING MESSAGE.
"#,
        ),
        (
            r#"select carrid, sum( price ) over( partition by carrid order by fldate rows between unbounded preceding and current row ) as s
    from sflight
    into table @data(t).
"#,
            r#"SELECT carrid,
       SUM( price ) OVER( PARTITION BY carrid ORDER BY fldate ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW ) AS s
    FROM sflight
    INTO TABLE @DATA(t).
"#,
        ),
        (
            r#"select carrid, first from scarr order by carrid descending nulls first, first ascending nulls last into table @data(t).
"#,
            r#"SELECT carrid, first
    FROM scarr
    ORDER BY carrid DESCENDING NULLS FIRST,
             first ASCENDING NULLS LAST
    INTO TABLE @DATA(t).
"#,
        ),
        (
            r#"x = filter #( itab except where a >= 3 ).
"#,
            r#"x = FILTER #( itab EXCEPT WHERE a >= 3 ).
"#,
        ),
        (
            r#"x = filter #( itab except using key sk where a >= 3 ).
"#,
            r#"x = FILTER #( itab EXCEPT USING KEY sk WHERE a >= 3 ).
"#,
        ),
        (
            r#"create object type type cl_abap_elemdescr.
"#,
            r#"CREATE OBJECT type TYPE cl_abap_elemdescr.
"#,
        ),
        (
            r#"x = |{ text-003 } { conv string( y ) }|.
"#,
            r#"x = |{ TEXT-003 } { CONV string( y ) }|.
"#,
        ),
        (
            r#"x = itab[ table key primary_key components id = 1 ]-name.
"#,
            r#"x = itab[ TABLE KEY primary_key COMPONENTS id = 1 ]-name.
"#,
        ),
        (
            r#"x = cond #( when a = 1 then 1 else throw zcx_x( message e005(zmsg) with a ) ).
"#,
            r#"x = COND #( WHEN a = 1 THEN 1 ELSE THROW zcx_x( MESSAGE e005(zmsg) WITH a ) ).
"#,
        ),
        (
            r#"x = cond #( when a = 1 then 1 else throw zcx_x( using message ) ).
"#,
            r#"x = COND #( WHEN a = 1 THEN 1 ELSE THROW zcx_x( USING MESSAGE ) ).
"#,
        ),
        (
            r#"loop at itab into data(wa) group by ( key = wa-a gi = group index gs = group size ) into data(grp).
endloop.
"#,
            r#"LOOP AT itab INTO DATA(wa) GROUP BY ( key = wa-a gi = GROUP INDEX gs = GROUP SIZE ) INTO DATA(grp).
ENDLOOP.
"#,
        ),
        (
            r#"x = cond #( when a = 1 then |{ d date = iso }| else `` ).
"#,
            r#"x = COND #( WHEN a = 1 THEN |{ d DATE = ISO }| ELSE `` ).
"#,
        ),
        (
            r#"insert report lv_prog from lt_src state 'I'.
"#,
            r#"INSERT REPORT lv_prog FROM lt_src STATE 'I'.
"#,
        ),
        (
            r#"delete report lv_prog.
"#,
            r#"DELETE REPORT lv_prog.
"#,
        ),
        (
            r#"types ind_wa type zs_x with indicators comp_ind.
"#,
            r#"TYPES ind_wa TYPE zs_x WITH INDICATORS comp_ind.
"#,
        ),
        (
            r#"x = value #( for w in itab where ( oref is instance of zcl_x ) ( w ) ).
"#,
            r#"x = VALUE #( FOR w IN itab WHERE ( oref IS INSTANCE OF zcl_x ) ( w ) ).
"#,
        ),
        (
            r#"x = |{ boolc( a is not initial ) }|.
"#,
            r#"x = |{ boolc( a IS NOT INITIAL ) }|.
"#,
        ),
        (
            r#"x = |{ cond #( when a is not initial then `x` else `y` ) }|.
"#,
            r#"x = |{ COND #( WHEN a IS NOT INITIAL THEN `x` ELSE `y` ) }|.
"#,
        ),
        (
            r#"loop at group grp into data(member).
endloop.
"#,
            r#"LOOP AT GROUP grp INTO DATA(member).
ENDLOOP.
"#,
        ),
        (
            r#"loop at group into data(wa).
endloop.
"#,
            r#"LOOP AT group INTO DATA(wa).
ENDLOOP.
"#,
        ),
        (
            r#"x = value #( itab[ key id a = 1 ] optional ).
"#,
            r#"x = VALUE #( itab[ KEY id a = 1 ] OPTIONAL ).
"#,
        ),
        (
            r#"x = filter lcl=>tt_flights( itab using key sk where a = 1 ).
"#,
            r#"x = FILTER lcl=>tt_flights( itab USING KEY sk WHERE a = 1 ).
"#,
        ),
    ]);
}

/// ABAP SQL aggregate functions are keywords where a bracket follows; a column
/// that is only named like one is a name.
#[test]
fn sql_aggregate_functions() {
    check(&[
        (
            "select string_agg( name, ',' ) from t into @data(agg).\n",
            "SELECT STRING_AGG( name, ',' ) FROM t INTO @DATA(agg).\n",
        ),
        (
            "select median( x ) from t into @lv.\n",
            "SELECT MEDIAN( x ) FROM t INTO @lv.\n",
        ),
        (
            "select stddev( a ) as s, var( a ) as v, corr( a, b ) as c, corr_spearman( a, b ) as r from t into @ls.\n",
            "SELECT STDDEV( a )           AS s,\n       VAR( a )              AS v,\n       CORR( a, b )          AS c,\n       CORR_SPEARMAN( a, b ) AS r\n    FROM t\n    INTO @ls.\n",
        ),
        (
            "select a, string_agg( name, ',' order by name ) as s from t group by a into table @lt.\n",
            "SELECT a,\n       STRING_AGG( name, ',' ORDER BY name ) AS s\n    FROM t\n    GROUP BY a\n    INTO TABLE @lt.\n",
        ),
        (
            "select var, median from t into table @lt.\n",
            "SELECT var, median FROM t INTO TABLE @lt.\n",
        ),
        (
            "select var as stddev, corr from t where var = 1 into table @lt.\n",
            "SELECT var  AS stddev,\n       corr\n    FROM t\n    WHERE var = 1\n    INTO TABLE @lt.\n",
        ),
        (
            "select max( var ) from t into @lv.\n",
            "SELECT MAX( var ) FROM t INTO @lv.\n",
        ),
    ]);
}

/// The aggregate functions follow `abap.keyword_case`. A word with a
/// lower-case letter keeps its case unless it is a keyword, so the mixed case
/// tells a function from a name.
#[test]
fn sql_aggregate_functions_follow_the_keyword_case_option() {
    let hint = LanguageHint::Path("t.prog.abap".into());
    let mut opts = Options::default();
    opts.lang.style = Style::Compact;
    opts.lang.abap_keyword_case = Case::Lower;
    for (input, expected) in [
        (
            "Select String_Agg( name, ',' ) From t Into @Data(agg).\n",
            "select string_agg( name, ',' ) from t into @data(agg).\n",
        ),
        (
            "Select Median( x ) From t Into @lv.\n",
            "select median( x ) from t into @lv.\n",
        ),
        (
            "Select Max( x ) From t Into @lv.\n",
            "select max( x ) from t into @lv.\n",
        ),
        (
            "Select Var, Median From t Into Table @lt.\n",
            "select Var, Median from t into table @lt.\n",
        ),
    ] {
        let r = format(input.as_bytes(), &hint, &opts);
        assert!(!r.has(Code::W003), "not recognized: {input}");
        let out = String::from_utf8(r.output.expect("output")).unwrap();
        assert_eq!(out, expected, "input: {input}");
    }
}

/// A name in an operand position stays a name, even when it is spelled like
/// a keyword of the statement elsewhere.
#[test]
fn operands_named_like_keywords() {
    check(&[
        (
            "submit zrep with s_b in lt and return.\n",
            "SUBMIT zrep WITH s_b IN lt AND RETURN.\n",
        ),
        (
            "submit zrep with p_a = lt with s_d between le and ge and return.\n",
            "SUBMIT zrep WITH p_a = lt WITH s_d BETWEEN le AND ge AND RETURN.\n",
        ),
        (
            "submit zrep with number eq user with selection-table lt_sel via job lv_job number number and return.\n",
            "SUBMIT zrep WITH number EQ user WITH SELECTION-TABLE lt_sel VIA JOB lv_job NUMBER number AND RETURN.\n",
        ),
        ("lv = conv #( key ).\n", "lv = CONV #( key ).\n"),
        (
            "lv = value #( lt[ key key components a = 1 ] ).\n",
            "lv = VALUE #( lt[ KEY key COMPONENTS a = 1 ] ).\n",
        ),
    ]);
}

/// The operand of `BASE` is a name, also when it is spelled like an operator
/// (`BASE lt ( 1 )` is not the comparison `BASE LT ( 1 )`).
#[test]
fn base_operand_named_like_operator() {
    let names = [
        "lt", "le", "gt", "ge", "eq", "ne", "in", "key", "base", "lt_tab",
    ];
    let mut compact = Vec::new();
    let mut aligned = Vec::new();
    for name in names {
        for (low, up) in [
            ("value #", "VALUE #"),
            ("new #", "NEW #"),
            ("value ty", "VALUE ty"),
        ] {
            compact.push((
                format!("x = {low}( base {name} ( 1 ) ).\n"),
                format!("x = {up}( BASE {name} ( 1 ) ).\n"),
            ));
        }
        aligned.push((
            format!("x = value #( base {name} ( 1 ) ).\n"),
            format!("x = VALUE #( BASE {name}\n             ( 1 ) ).\n"),
        ));
    }
    let compact: Vec<(&str, &str)> = compact
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let aligned: Vec<(&str, &str)> = aligned
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    check(&compact);
    check_style(Style::Aligned, "t.prog.abap", &aligned);
}

/// Formats `expected` (a statement in its final case) in both styles and
/// compares it with the layout ignored: the case of every word must stay.
fn check_case_in_both_styles(expected: &str) {
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let hint = LanguageHint::Path("t.prog.abap".into());
    for style in [Style::Compact, Style::Aligned] {
        let mut opts = Options::default();
        opts.lang.style = style;
        for src in [expected.to_ascii_lowercase(), expected.to_string()] {
            let r = format(src.as_bytes(), &hint, &opts);
            assert!(!r.has(Code::W003), "not recognized: {src}");
            let out = String::from_utf8(r.output.expect("output")).unwrap();
            assert_eq!(squash(&out), squash(expected), "{style:?} input: {src}");
        }
    }
}

/// A word that is spelled like a constructor keyword but stands where the
/// grammar wants an operand is a name: the operand of `BASE ( … )`, the whole
/// content of a row or body, the first operand of `SWITCH` and `FILTER`, an
/// iteration source, a component after `EXCEPT` of `CORRESPONDING`.
#[test]
fn operands_named_like_constructor_keywords() {
    let names = [
        "in", "base", "for", "let", "then", "until", "while", "where", "default", "optional",
        "mapping", "except", "using", "group", "index", "into", "next", "init", "when", "else",
    ];
    let templates = [
        "x = VALUE #( BASE QQ ( 1 ) ).",
        "x = CORRESPONDING #( BASE ( QQ ) src ).",
        "x = VALUE #( ( QQ ) ).",
        "x = VALUE #( LET QQ = 1 IN ( QQ ) ).",
        "x = VALUE #( LET y = QQ IN ( y ) ).",
        "x = VALUE #( FOR QQ IN y ( QQ ) ).",
        "x = VALUE #( FOR y IN QQ ( y ) ).",
        "x = VALUE #( FOR y IN QQ WHERE ( a = QQ ) ( y ) ).",
        "x = VALUE #( FOR GROUPS g OF y IN QQ GROUP BY y-a ( g ) ).",
        "x = VALUE #( tab[ 1 ] DEFAULT QQ ).",
        "x = CORRESPONDING #( src MAPPING a = QQ EXCEPT QQ ).",
        "x = CORRESPONDING #( src EXCEPT a QQ ).",
        "x = REDUCE i( INIT s = QQ FOR y IN QQ NEXT s = s + QQ ).",
        "x = COND #( WHEN QQ IS INITIAL THEN QQ ELSE QQ ).",
        "x = SWITCH #( QQ WHEN 1 THEN QQ ELSE QQ ).",
        "x = VALUE #( QQ ).",
        "x = CONV i( QQ ).",
        "x = FILTER #( QQ EXCEPT IN QQ WHERE a = b ).",
        "x = VALUE #( BASE ( VALUE #( FOR y IN QQ ( y ) ) ) ( QQ ) ).",
    ];
    for name in names {
        for t in templates {
            check_case_in_both_styles(&t.replace("QQ", name));
        }
    }
}

/// Keywords in keyword positions stay upper case, also inside `BASE ( … )`.
#[test]
fn constructor_keywords_in_keyword_positions() {
    for src in [
        "x = VALUE #( FOR wa IN itab WHERE ( a = 1 ) ( wa ) ).",
        "x = VALUE #( LET y = 1 IN ( y ) ).",
        "x = VALUE #( BASE ls ( 1 ) ).",
        "x = VALUE #( BASE ls FOR y IN z ( y ) ).",
        "x = VALUE #( FOR i = 1 UNTIL i > 3 ( i ) ).",
        "x = VALUE #( FOR i = 1 WHILE i < 3 ( i ) ).",
        "x = VALUE #( FOR y IN z INDEX INTO i ( y ) ).",
        "x = VALUE #( FOR GROUPS g OF y IN z GROUP BY y-a ( VALUE #( FOR m IN GROUP g ( m ) ) ) ).",
        "x = VALUE #( tab[ 1 ] DEFAULT 0 ).",
        "x = VALUE #( tab[ 1 ] OPTIONAL ).",
        "x = FILTER #( itab EXCEPT IN ftab WHERE a = b ).",
        "x = FILTER #( itab EXCEPT IN ftab USING KEY k WHERE a = b ).",
        "x = FILTER #( itab EXCEPT USING KEY k WHERE a = b ).",
        "x = FILTER #( itab IN ftab WHERE a = b ).",
        "x = REDUCE i( INIT s = 0 FOR y IN z NEXT s = s + y ).",
        "x = REDUCE i( LET q = 1 IN INIT s = q FOR y IN z NEXT s = s + y ).",
        "x = COND #( WHEN a = 1 THEN b ELSE c ).",
        "x = COND #( LET q = 1 IN WHEN a = q THEN b ELSE c ).",
        "x = SWITCH #( a WHEN 1 THEN b ELSE c ).",
        "x = CONV i( LET q = 1 IN q ).",
        "x = CORRESPONDING #( BASE ( lt ) src MAPPING a = b EXCEPT c d ).",
        "x = CORRESPONDING #( src EXCEPT * ).",
        "x = CORRESPONDING #( DEEP src ).",
        "x = CORRESPONDING #( DEEP BASE ( dst ) src ).",
        "x = CORRESPONDING #( APPENDING ( dst ) src ).",
        "x = CORRESPONDING #( DEEP APPENDING ( dst ) src ).",
        "x = CORRESPONDING #( src MAPPING a = b EXCEPT c ).",
        "x = VALUE #( BASE ( VALUE #( FOR y IN z ( y ) ) ) ( 1 ) ).",
        "x = VALUE #( BASE ( VALUE #( LET q = 1 IN ( q ) ) ) ( 1 ) ).",
        "x = VALUE #( BASE ( VALUE #( BASE ls ( 1 ) ) ) ( 2 ) ).",
        "x = CORRESPONDING #( BASE ( VALUE #( BASE ls ( 1 ) ) ) src ).",
    ] {
        check_case_in_both_styles(src);
    }
}

#[test]
fn more_keywords() {
    check(&[
        (
            "data lt type table of ty with header line.\n",
            "DATA lt TYPE TABLE OF ty WITH HEADER LINE.\n",
        ),
        (
            "data lt type standard table of ty with default key with header line initial size 0.\n",
            "DATA lt TYPE STANDARD TABLE OF ty WITH DEFAULT KEY WITH HEADER LINE INITIAL SIZE 0.\n",
        ),
        (
            "call function 'X' starting new task t destination in group default exporting a = 1.\n",
            "CALL FUNCTION 'X' STARTING NEW TASK t DESTINATION IN GROUP DEFAULT EXPORTING a = 1.\n",
        ),
        (
            "call function 'X' starting new task task destination in group group exporting a = 1.\n",
            "CALL FUNCTION 'X' STARTING NEW TASK task DESTINATION IN GROUP group EXPORTING a = 1.\n",
        ),
        (
            "call function 'X' destination default exporting a = 1.\n",
            "CALL FUNCTION 'X' DESTINATION default EXPORTING a = 1.\n",
        ),
    ]);
}

/// Keywords that statement grammars once missed: additions (`PERCENTAGE`,
/// `THEN … UNTIL`, `GIVING`, `VALUE(` of `CLASS-EVENTS`, …), keywords next
/// to a pragma, and keywords before a name spelled like a keyword. The
/// names stay names.
#[test]
fn keywords_grammars_missed() {
    for src in [
        "MOVE a TO b PERCENTAGE 50 LEFT.",
        "MOVE a TO right.",
        "ADD a THEN b UNTIL c TO d.",
        "ADD a THEN b UNTIL c GIVING d ACCORDING TO e.",
        "ADD a FROM 1 TO 3 GIVING d.",
        "CLEAR a WITH NULL.",
        "CLEAR a WITH b IN CHARACTER MODE.",
        "lo->put( EXPORTING exporting = 1 ).",
        "lo->put( EXPORTING a = exporting importing = 1 ).",
        "lo->put( EXPORTING ##needed a = 1 IMPORTING ##needed b = c ).",
        "METHODS m IMPORTING iv_a ##needed TYPE i iv_b TYPE i.",
        "METHODS m IMPORTING type TYPE REF TO cl_abap_datadescr RETURNING VALUE(val) TYPE REF TO cl_x.",
        "METHODS m IMPORTING a TYPE i b TYPE i DEFAULT 1 PREFERRED PARAMETER type.",
        "METHODS m RAISING RESUMABLE(cx_a) cx_b.",
        "CLASS-METHODS m IMPORTING like LIKE x.",
        "CLASS-EVENTS e EXPORTING VALUE(p) TYPE i.",
        "CLASS c DEFINITION PUBLIC FINAL FOR EVENTS OF zi_entity.\nENDCLASS.",
        "COMMIT ENTITIES RESPONSES FAILED DATA(f) REPORTED DATA(r).",
        "COMMIT ENTITIES RESPONSES OF lt_dyn.",
        "DELETE TABLE itab WITH TABLE KEY ('sk') COMPONENTS ('col2') = 1.",
        "INSERT LINES OF itab USING KEY ('sk') INTO TABLE jtab.",
        "x = itab[ KEY ('sk') COMPONENTS ('col1') = 1 ].",
        "RECEIVE RESULTS FROM FUNCTION 'f' EXCEPTIONS system_failure = 1 MESSAGE msg.",
        "UPDATE ('zt') FROM TABLE @it INDICATORS (dyn).",
        "SELECT a FROM t WHERE b = ANY ( SELECT c FROM u ) INTO TABLE @DATA(r).",
        "SELECT a FROM t WHERE b = SOME ( SELECT c FROM u ) INTO TABLE @DATA(r).",
        "SELECT a FROM t INTERSECT SELECT a FROM u INTO TABLE @DATA(r).",
        "WITH +c AS ( SELECT a, SUM( b ) AS s FROM t GROUP BY a ) SELECT * FROM +c INTO TABLE @DATA(r).",
    ] {
        check_case_in_both_styles(src);
    }
}

/// GEN-CASE-001: a statement without grammar (W003) keeps the case of every
/// word, also inside constructor expressions.
#[test]
fn unrecognized_statements_keep_their_case() {
    let hint = LanguageHint::Path("t.prog.abap".into());
    for src in [
        "mymacro conv string( for ) 'x'.\n",
        "zz value #( base lt ( 1 ) ).\n",
    ] {
        let r = format(src.as_bytes(), &hint, &Options::default());
        assert!(r.has(Code::W003), "recognized: {src}");
        assert_eq!(String::from_utf8(r.output.unwrap()).unwrap(), src);
    }
}

/// Statements and additions found missing by comparing the grammars with the
/// ABAP keyword documentation (release 8.16): obsolete statements, RAP
/// statements, the openers and closers of embedded code, and the ABAP SQL
/// additions of 8.16.
#[test]
fn keyword_documentation_statements() {
    for src in [
        "CLASS-POOL MESSAGE-ID zmsg.",
        "INTERFACE-POOL.",
        "NEW-SECTION.",
        "TRY.\n  x = 1.\nCATCH cx_root.\n  RETRY.\nENDTRY.",
        "ON CHANGE OF a OR b.\n  WRITE a.\nENDON.",
        "PROVIDE FIELDS * FROM it1 INTO wa1 VALID f1 BOUNDS b1 AND e1 WHERE c = 1 \
         FIELDS c2 FROM it2 INTO wa2 VALID f2 BOUNDS b2 AND e2 BETWEEN lo AND hi INCLUDING GAPS.\nENDPROVIDE.",
        "SET ASSOCIATION mesh-node LIKE wa.",
        "SET HOLD DATA ON.",
        "SET HOLD DATA OFF.",
        "MAXIMUM a.",
        "MINIMUM a.",
        "SUMMING a.",
        "TRACE-ENTRY a.",
        "SYNTAX-TRACE ON.",
        "SYNTAX-TRACE OFF.",
        "SYNTAX-CHECK FOR DYNPRO h f e m MESSAGE m LINE l WORD w.",
        "SET ENTITIES OF zi_root BLOCKED.",
        "SET ENTITIES OF zi_root UNBLOCKED.",
        "SET FLAGS ls_c FROM NAMES lt_f MAPPING TYPE zs_t.",
        "SET NAMES lt_f FROM FLAGS ls_c MAPPING LIKE ls_v.",
        "CONVERT KEY OF zi_root FROM TEMPORARY ls_pre TO ls_final.",
        "AUTHORITY-CHECK DISABLE BEGIN CONTEXT zi_root~ctx.",
        "AUTHORITY-CHECK DISABLE END.",
        "COMMIT ENTITIES BEGIN.",
        "COMMIT ENTITIES END.",
        "ENHANCEMENT-SECTION zs SPOTS zspot STATIC.\n  WRITE a.\nEND-ENHANCEMENT-SECTION.",
        "ENHANCEMENT 1 zenh.\n  WRITE a.\nENDENHANCEMENT.",
        "EXEC SQL PERFORMING frm.\n  select a into :b from t\nENDEXEC.",
        "DEFINE mac.\n  write &1.\nEND-OF-DEFINITION.",
    ] {
        check_case_in_both_styles(src);
    }
}

#[test]
fn keyword_documentation_sql_816() {
    for src in [
        "SELECT * FROM zt WITH PRIVILEGED ACCESS INTO TABLE @DATA(r).",
        "SELECT * FROM zt INTO TABLE @DATA(r) OPTIONS PRIVILEGED ACCESS BYPASSING BUFFER.",
        "SELECT * FROM zt INTO TABLE @DATA(r) OPTIONS USING ALL CLIENTS.",
        "SELECT * FROM zt INTO TABLE @DATA(r) OPTIONS CONNECTION r3.",
        "SELECT * FROM zt PROVIDED BY zschema INTO TABLE @DATA(r).",
        "SELECT * FROM @itab AS i DECLARE CLIENT col INTO TABLE @DATA(r).",
        "SELECT * FROM zt EXPOSE CLIENT AS cl USING ALL CLIENTS INTO TABLE @DATA(r).",
        "SELECT * FROM zt USING CLIENTS IN @rng INTO TABLE @DATA(r).",
        "SELECT a, COUNT( * ) AS c FROM zt GROUP BY GROUPING SETS ( ( a ), ( ) ) INTO TABLE @DATA(r).",
        "UPDATE zt SET col = 1 WHERE id = 2 OPTIONS PRIVILEGED ACCESS.",
        "DELETE FROM zt WHERE id = 2 OPTIONS PRIVILEGED ACCESS.",
        "INSERT zt FROM @ls OPTIONS PRIVILEGED ACCESS.",
        "MODIFY zt FROM TABLE @lt OPTIONS CONNECTION r3.",
        "WITH (dyn) INTO TABLE @DATA(r) UP TO 10 ROWS OPTIONS PRIVILEGED ACCESS.",
        "WITH (dyn) INTO @DATA(wa).\n  WRITE wa.\nENDWITH.",
        "OPEN CURSOR @DATA(c) FOR (dyn) UP TO 5 ROWS OPTIONS BYPASSING BUFFER.",
        "OPEN CURSOR WITH HOLD @DATA(c) FOR (dyn).",
        "SELECT * FROM HIERARCHY( SOURCE zsrc CHILD TO PARENT ASSOCIATION _parent \
         PERIOD FROM vf TO vt VALID FROM @d1 TO @d2 START WHERE id = 1 \
         SIBLINGS ORDER BY id DESCENDING DEPTH 3 MULTIPLE PARENTS NOT ALLOWED \
         ORPHANS ROOT CYCLES BREAKUP LOAD BULK GENERATE SPANTREE CACHE ON ) AS h \
         INTO TABLE @DATA(r).",
        "SELECT * FROM HIERARCHY( SOURCE zt LEVELS ( a, b ) CACHE FORCE ) INTO TABLE @DATA(r).",
        "SELECT * FROM HIERARCHY_DESCENDANTS( SOURCE zh START WHERE id = 1 DISTANCE FROM 1 TO 2 ) \
         INTO TABLE @DATA(r).",
        "SELECT * FROM HIERARCHY_DESCENDANTS_AGGREGATE( SOURCE zh AS h JOIN zt AS t ON h~id = t~id \
         MEASURES SUM( t~amount ) AS total WHERE h~depth = 1 WITH SUBTOTAL WITH NOT MATCHED ) \
         INTO TABLE @DATA(r).",
        "SELECT * FROM HIERARCHY_ANCESTORS_AGGREGATE( SOURCE zh START WHERE depth = 2 \
         MEASURES COUNT( * ) AS cnt ) INTO TABLE @DATA(r).",
        "CLASS c DEFINITION.\n  PUBLIC SECTION.\n    \
         CLASS-METHODS m AMDP OPTIONS CDS SESSION CLIENT DEPENDENT FOR DDL OBJECT.\n    \
         CLASS-METHODS n FOR SQL SERVICE.\nENDCLASS.",
    ] {
        check_case_in_both_styles(src);
    }
}

/// The additions above are keywords only in their phrase: a column or
/// variable named like one keeps its case.
#[test]
fn keyword_documentation_names_stay_names() {
    check(&[
        (
            "select * from +r order by name, connection into table @data(t).\n",
            "SELECT * FROM +r ORDER BY name, connection INTO TABLE @DATA(t).\n",
        ),
        (
            "select clients, access from zt into table @data(t).\n",
            "SELECT clients, access FROM zt INTO TABLE @DATA(t).\n",
        ),
        (
            "select * from hierarchy( source zh start where depth = measures ) into table @data(t).\n",
            "SELECT * FROM HIERARCHY( SOURCE zh START WHERE depth = measures ) INTO TABLE @DATA(t).\n",
        ),
        (
            "insert options into table lt.\n",
            "INSERT options INTO TABLE lt.\n",
        ),
    ]);
}

/// GEN-SAFETY-001: the body of an AMDP method stays as written, its closer
/// is a keyword.
#[test]
fn closer_after_embedded_body() {
    let src = "CLASS c IMPLEMENTATION.\n  method m by database procedure for hdb language sqlscript.\n    select   *   from t;\n  endmethod.\nENDCLASS.\n";
    let expected = "CLASS c IMPLEMENTATION.\n  METHOD m BY DATABASE PROCEDURE FOR HDB LANGUAGE SQLSCRIPT.\n    select   *   from t;\n  ENDMETHOD.\nENDCLASS.\n";
    check_style(Style::Aligned, "t.clas.abap", &[(src, expected)]);
}

/// Chains whose items carry a trailing pragma, DML chains, a pragma after
/// the assignment operator and the word operators DIV and MOD used as
/// names: all recognized, so their keywords are upper-cased.
#[test]
fn chains_pragmas_and_operator_names() {
    check(&[
        (
            "constants: a type i value 1 ##NO_TEXT,\n  bb type i value 2.\n",
            "CONSTANTS: a TYPE i VALUE 1 ##NO_TEXT, bb TYPE i VALUE 2.\n",
        ),
        (
            "delete from: ztab1, ztab2.\n",
            "DELETE FROM: ztab1, ztab2.\n",
        ),
        (
            "data(r) = ##NO_TEXT `abc`.\n",
            "DATA(r) = ##NO_TEXT `abc`.\n",
        ),
        ("data(x) = div + mod.\n", "DATA(x) = div + mod.\n"),
        ("x = div( 1 ).\n", "x = div( 1 ).\n"),
        ("method mod.\nendmethod.\n", "METHOD mod.\nENDMETHOD.\n"),
        ("x = a div b.\n", "x = a DIV b.\n"),
    ]);
}
