REPORT zfix_all.

PARAMETERS p_max TYPE i DEFAULT 10.
DATA gv_flag TYPE abap_bool.
DATA gv_a    TYPE i.
DATA gv_b    TYPE i.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING io_object    TYPE REF TO object
      RETURNING VALUE(rv_ok) TYPE abap_bool.

    METHODS handle
      IMPORTING iv_event TYPE i
                iv_other TYPE i
                !text    TYPE string.

    METHODS on_changed FOR EVENT changed OF lcl_demo
      IMPORTING e_row e_column !sender.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lt_items TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA lv_count TYPE i.
    DATA lv_other TYPE i.
    DATA eq       TYPE i.
    FIELD-SYMBOLS <ls_item> TYPE i.

    " all three rules in one statement or file
    IF lv_count = 1 AND io_object IS NOT BOUND.
      lv_count = 2.
    ELSEIF lv_count <> 2 OR lv_other IS NOT INITIAL.
      lv_count = 3.
    ENDIF.

    IF lv_count <> 1.
      RETURN.
    ENDIF.
    ASSERT <ls_item> IS NOT ASSIGNED.
    IF lv_other IS INITIAL.
      RETURN.
    ENDIF.
    CHECK: lv_count = 1, NOT lv_other IS INITIAL.
    rv_ok = xsdbool( lv_count IS NOT INITIAL AND lv_other >= p_max ).
    lv_other = lv_count.
    lv_other = 1.

    LOOP AT lt_items ASSIGNING <ls_item> WHERE table_line > p_max AND table_line IS NOT INITIAL.
      lv_count += 1.
    ENDLOOP.

    " comments near the anchors
    IF lv_count < " the lower limit
      3.
      lv_count = 4.
    ENDIF.
    IF " still needed?
      lv_other IS NOT INITIAL.
      lv_count = 5.
    ENDIF.
    DATA " comment on declaration
    lv_late TYPE i.
    DATA lv_pragma TYPE i ##NEEDED.

    " the rules ABAP-FIX-004 to 009
    lv_other = lv_count.
    lv_count = lv_other.
    lv_other = lv_count ##NEEDED.
    MOVE EXACT lv_count TO lv_other.
    lv_other = lv_count.
    lv_count = lv_other.
    rv_ok = io_object->check( iv_a = 1 ).
    lv_count += 1.
    lv_count += 2.
    lv_count -= lv_other. " one less
    lv_count *= p_max.
    lv_count /= 2.
    ADD lv_count THEN lv_other UNTIL p_max GIVING lv_late.
    IF lv_count = 1 AND lv_other IS NOT INITIAL.
      lv_count = 8.
    ENDIF.
    IF lv_count <> 3.
      RETURN.
    ENDIF.
    rv_ok = xsdbool( lv_count = 3 ).
    rv_ok = io_object->check( iv_a = lv_count ).
    io_object->check( EXPORTING iv_a = lv_count
                      IMPORTING ev_b = lv_other ).

    " forms that stay as written
    IF eq EQ 1 OR NOT ( lv_count IS INITIAL ).
      lv_count = 6.
    ENDIF.
    IF NOT lv_count IS NOT INITIAL.
      lv_count = 7.
    ENDIF.
    DATA ##NEEDED: lv_p TYPE i.
    DATA lv_c      TYPE i.
    DATA lv_d      TYPE i.
    SUBMIT zreport WITH p_flag EQ abap_true AND RETURN.
  ENDMETHOD.
ENDCLASS.

" a structure over several statements: the colons inside stay
TYPES BEGIN OF ty_row.
  TYPES: count TYPE i.
TYPES: END OF ty_row.
DATA gs_row TYPE ty_row.

CLASS lcl_more DEFINITION.
  PUBLIC SECTION.
    DATA mv_total TYPE i.

    METHODS constructor
      IMPORTING iv_x TYPE i OPTIONAL.

    METHODS compute
      IMPORTING io_peer TYPE REF TO lcl_more.

    METHODS get
      RETURNING VALUE(rv_value) TYPE i.

    METHODS get_into
      IMPORTING iv_a            TYPE i
      RETURNING VALUE(rv_value) TYPE i.
ENDCLASS.


CLASS lcl_more IMPLEMENTATION.
  METHOD constructor.
    DATA lt_values TYPE STANDARD TABLE OF i WITH EMPTY KEY.

    ASSIGN lt_values[ 1 ] TO FIELD-SYMBOL(<lv_value>).
    IF sy-subrc = 0.
      <lv_value> = iv_x.
    ENDIF.
  ENDMETHOD.

  METHOD get.
    rv_value = 1.
  ENDMETHOD.

  METHOD get_into.
    rv_value = iv_a.
  ENDMETHOD.

  METHOD compute.
    DATA lo_new   TYPE REF TO lcl_more.
    DATA lo_other TYPE REF TO lcl_more.
    DATA lt_rows  TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA lv_rows  TYPE i.
    DATA lv_value TYPE i.
    DATA lv_sum   TYPE i.
    DATA lv_flag  TYPE c LENGTH 1.
    DATA lv_text  TYPE c LENGTH 20.

    " ABAP-FIX-024, then ABAP-FIX-003
    CLEAR io_peer.

    " ABAP-FIX-006: next to ABAP-FIX-005
    lv_value += 1.
    lv_sum = lv_value.
    lv_sum += lv_value * 2.
    lv_sum = lv_sum + lv_value - 1.
    lv_sum -= 1.

    " ABAP-FIX-010, with ABAP-FIX-003 in front of it
    lo_new = NEW #( ).
    lo_other = NEW #( iv_x = 1 ).
    mv_total = lo_new->get( ) + lo_other->get( ).

    " ABAP-FIX-011
    IF mv_total < 0.
      RAISE EXCEPTION NEW cx_sy_arithmetic_error( textid = cx_sy_arithmetic_error=>cx_root ).
    ENDIF.

    " ABAP-FIX-012, then ABAP-FIX-008, then ABAP-FIX-013
    lv_value = io_peer->get_into( iv_a = 1 ).
    io_peer->get( ).

    " ABAP-FIX-014
    lv_rows = lines( lt_rows ).
    lv_rows = lines( lt_rows ).

    " ABAP-FIX-015
    lv_flag = 'X'.
    lv_text = 'text'.
  ENDMETHOD.
ENDCLASS.


CLASS ltcl_all DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
  PRIVATE SECTION.
    METHODS check FOR TESTING.
ENDCLASS.


CLASS ltcl_all IMPLEMENTATION.
  METHOD check.
    DATA lv_text  TYPE string.
    DATA lv_name  TYPE string.
    DATA lv_count TYPE i.
    DATA lv_ok    TYPE abap_bool.
    DATA lt_x     TYPE STANDARD TABLE OF zs_line WITH EMPTY KEY.

    " ABAP-FIX-020 and ABAP-FIX-021
    lv_text = |Name:{ lv_name }|.
    lt_x = VALUE #( a = 1
                    ( b = 2 )
                    ( b = 3 ) ).

    " ABAP-FIX-017, also behind ABAP-FIX-012 and ABAP-FIX-008
    cl_abap_unit_assert=>assert_equals( exp = 'Name: '
                                        act = lv_text ).
    cl_abap_unit_assert=>assert_equals( exp = 2
                                        act = lv_count ).

    " ABAP-FIX-018 and ABAP-FIX-019, also behind ABAP-FIX-017
    cl_abap_unit_assert=>assert_true( act = lv_ok
                                      msg = 'ok' ).
    READ TABLE lt_x INDEX 1 TRANSPORTING NO FIELDS.
    cl_abap_unit_assert=>assert_subrc( ).
  ENDMETHOD.
ENDCLASS.


CLASS lcl_flow DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING it_items TYPE STANDARD TABLE
                iv_a     TYPE i.

    METHODS finish
      IMPORTING iv_a TYPE i.
ENDCLASS.


CLASS lcl_flow IMPLEMENTATION.
  METHOD run.
    DATA lv_count TYPE i.
    DATA a        TYPE i.
    DATA b        TYPE i.
    DATA c        TYPE i.
    DATA d        TYPE i.
    DATA e        TYPE i.
    DATA f        TYPE i.
    DATA g        TYPE i.
    DATA h        TYPE i.
    FIELD-SYMBOLS <ls_item> TYPE any.

    " ABAP-FIX-027: next to ABAP-FIX-002, ABAP-FIX-030 counts what it wrote
    LOOP AT it_items ASSIGNING <ls_item>.
      IF <ls_item> IS INITIAL.
        CONTINUE.
      ENDIF.
      IF iv_a <> 1.
        CONTINUE.
      ENDIF.
      a = 1.
      b = 2.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      h = 8.
    ENDLOOP.

    " ABAP-FIX-028, ABAP-FIX-029
    lv_count = lines( it_items ).
    IF lv_count <= 0.
      RETURN.
    ENDIF.
    IF lv_count = 5.
      RETURN.
    ENDIF.
  ENDMETHOD.

  METHOD finish.
    " ABAP-FIX-031
    a = iv_a.
    IF iv_a = 0.
      RETURN.
    ENDIF.
    b = 2.
    c = 3.
    d = 4.
    e = 5.
    f = 6.
    g = 7.
    h = 8.
    i = 9.
  ENDMETHOD.
ENDCLASS.


CLASS lcl_text DEFINITION.
  PUBLIC SECTION.
    DATA mv_text TYPE string.

    METHODS clean
      IMPORTING iv_in TYPE string.
ENDCLASS.


CLASS lcl_text IMPLEMENTATION.
  METHOD clean.
    " ABAP-FIX-040, ABAP-FIX-041, ABAP-FIX-042
    DATA lv_t TYPE string.

    lv_t = iv_in.
    lv_t = condense( lv_t ).
    lv_t = to_upper( lv_t ).
    mv_text = lv_t.
  ENDMETHOD.
ENDCLASS.

" ABAP-FIX-032: text that the formatter indents
" and a second line of it, separate from the first
DATA gv_note TYPE string.
* kept: code
* gv_note = 'x'.
DATA gv_p    TYPE i ##NEEDED.
DATA gv_q    TYPE i.
gv_note = 'abc' ##NO_TEXT. " texts

CLASS lcl_names DEFINITION.
  PUBLIC SECTION.
    METHODS name
      IMPORTING is_row         TYPE I_CountryText
      RETURNING VALUE(rv_name) TYPE I_CountryText-CountryName.
ENDCLASS.


CLASS lcl_names IMPLEMENTATION.
  METHOD name.
    " ABAP-FIX-038, then format prints the words it left in lower case
    rv_name = is_row-CountryName.
  ENDMETHOD.
ENDCLASS.
