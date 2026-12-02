REPORT zfix_018.

CLASS ltcl_flags DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
  PRIVATE SECTION.
    DATA mo_cut TYPE REF TO lcl_flags.
    METHODS valid FOR TESTING.
    METHODS kept FOR TESTING.
ENDCLASS.

CLASS ltcl_flags IMPLEMENTATION.
  METHOD valid.
    DATA lv_is_json TYPE abap_bool.
    DATA ls_result TYPE zs_result.

    " rewritten: act = goes with exp when only the two are passed
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_is_json ).
    cl_abap_unit_assert=>assert_equals( act = lv_is_json exp = abap_false ).
    cl_abap_unit_assert=>assert_equals( act = ls_result-valid exp = abap_false msg = 'must be invalid' ).
    cl_abap_unit_assert=>assert_equals( msg = 'valid' exp = ABAP_TRUE act = mo_cut->mv_done ).
    cl_abap_unit_assert=>assert_equals( EXPORTING exp = abap_true act = lv_is_json ).
    CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( EXP = ABAP_FALSE ACT = LV_IS_JSON QUIT = IF_ABAP_UNIT_CONSTANT=>QUIT-NO ).
    cl_abap_unit_assert=>assert_equals( act = mo_cut->mv_done " after run
                                        exp = abap_true ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_is_json ) ##NEEDED.
  ENDMETHOD.

  METHOD kept.
    DATA lv_flag TYPE abap_bool.
    DATA lv_flags TYPE c LENGTH 5.
    DATA lv_failed TYPE abap_bool.
    FIELD-SYMBOLS <lv_flag> TYPE abap_bool.

    " a call, a field symbol, a system field, an offset, a literal
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = mo_cut->is_valid( ) ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = <lv_flag> ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = sy-batch ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flags+1 ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flags(1) ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = 'X' ).
    " other parameters, other values of exp
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag tol = 1 ).
    cl_abap_unit_assert=>assert_equals( exp = abap_undefined act = lv_flag ).
    cl_abap_unit_assert=>assert_equals( exp = space act = lv_flag ).
    cl_abap_unit_assert=>assert_equals( exp = 'X' act = lv_flag ).
    " not standalone, a chain, a comment line on a removed token
    lv_failed = cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true act = lv_flag ), foo.
    cl_abap_unit_assert=>assert_equals(
*     act = lv_old
      exp = abap_true act = lv_flag ).
    cl_abap_unit_assert=>assert_equals( exp = abap_true " expected
                                        act = lv_flag ).
    " another class
    mo_assert->assert_equals( exp = abap_true act = lv_flag ).
  ENDMETHOD.
ENDCLASS.
