REPORT zfix_017.

CLASS ltcl_calc DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
  PRIVATE SECTION.
    DATA mo_cut TYPE REF TO lcl_calc.
    METHODS total FOR TESTING.
    METHODS between FOR TESTING.
    METHODS text FOR TESTING.
ENDCLASS.

CLASS ltcl_calc IMPLEMENTATION.
  METHOD total.
    DATA lv_count TYPE i.
    DATA lv_total TYPE i.
    DATA lv_rc TYPE i.
    FIELD-SYMBOLS <ls_line> TYPE zs_line.

    " act before exp: reordered
    cl_abap_unit_assert=>assert_equals( act = lv_count exp = 3 ).
    cl_abap_unit_assert=>assert_equals( act = lv_count exp = 3 msg = 'count' ).
    cl_abap_unit_assert=>assert_equals( msg = 'wrong total' exp = 5 act = mo_cut->sum( ) ).
    cl_abap_unit_assert=>assert_equals( EXPORTING act = <ls_line>-amount exp = lv_total ).
    cl_abap_unit_assert=>assert_subrc( act = lv_rc exp = 4 ).
    cl_abap_unit_assert=>assert_differs( act = lv_count exp = 0 ).
    cl_abap_unit_assert=>assert_equals( act = lv_count " actual
                                        exp = 1 ).
    CL_ABAP_UNIT_ASSERT=>ASSERT_EQUALS( ACT = lv_count EXP = 2 ).
    cl_abap_unit_assert=>assert_equals( act = lv_count exp = 3 ) ##NEEDED.

    " kept: in order, a call and a variable, two fallible data objects,
    " a comment line, another class
    cl_abap_unit_assert=>assert_equals( exp = 3 act = lv_count msg = 'm' ).
    cl_abap_unit_assert=>assert_equals( act = mo_cut->get_total( ) exp = lv_total ).
    cl_abap_unit_assert=>assert_equals( act = <ls_line>-x exp = mo_cut->y ).
    cl_abap_unit_assert=>assert_equals(
*     msg = 'old message'
      act = lv_count exp = 3 ).
    mo_assert->assert_equals( act = lv_count exp = 3 ).
    cl_abap_unit_assert=>assert_subrc( ).
  ENDMETHOD.

  METHOD between.
    DATA lv_n TYPE i.
    cl_abap_unit_assert=>assert_number_between( number = lv_n upper = 10 lower = 5 ).
  ENDMETHOD.

  METHOD text.
    DATA lv_text TYPE string.
    cl_abap_unit_assert=>assert_text_matches( text = lv_text pattern = 'a.*' ).
    cl_abap_unit_assert=>assert_char_cp( act = lv_text exp = 'a*' ).
    cl_abap_unit_assert=>assert_table_contains( table = mt_rows line = ls_row ).
  ENDMETHOD.
ENDCLASS.
