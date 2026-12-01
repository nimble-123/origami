REPORT zfix_017.

CLASS ltcl_calc DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
  PRIVATE SECTION.
    DATA mo_cut TYPE REF TO lcl_calc.

    METHODS total   FOR TESTING.
    METHODS between FOR TESTING.
    METHODS text    FOR TESTING.
ENDCLASS.


CLASS ltcl_calc IMPLEMENTATION.
  METHOD total.
    DATA lv_count TYPE i.
    DATA lv_total TYPE i.
    DATA lv_rc    TYPE i.
    FIELD-SYMBOLS <ls_line> TYPE zs_line.

    " act before exp: reordered
    cl_abap_unit_assert=>assert_equals( exp = 3
                                        act = lv_count ).
    cl_abap_unit_assert=>assert_equals( exp = 3
                                        act = lv_count
                                        msg = 'count' ).
    cl_abap_unit_assert=>assert_equals( exp = 5
                                        act = mo_cut->sum( )
                                        msg = 'wrong total' ).
    cl_abap_unit_assert=>assert_equals( EXPORTING exp = lv_total
                                                  act = <ls_line>-amount ).
    cl_abap_unit_assert=>assert_subrc( exp = 4
                                       act = lv_rc ).
    cl_abap_unit_assert=>assert_differs( exp = 0
                                         act = lv_count ).
    cl_abap_unit_assert=>assert_equals( exp = 1
                                        act = lv_count " actual
    ).
    cl_abap_unit_assert=>assert_equals( exp = 2
                                        act = lv_count ).
    cl_abap_unit_assert=>assert_equals( exp = 3
                                        act = lv_count ) ##NEEDED.

    " kept: in order, a call and a variable, two fallible data objects,
    " a comment line, another class
    cl_abap_unit_assert=>assert_equals( exp = 3
                                        act = lv_count
                                        msg = 'm' ).
    cl_abap_unit_assert=>assert_equals( act = mo_cut->get_total( )
                                        exp = lv_total ).
    cl_abap_unit_assert=>assert_equals( act = <ls_line>-x
                                        exp = mo_cut->y ).
    cl_abap_unit_assert=>assert_equals(
*     msg = 'old message'
                                        act = lv_count
                                        exp = 3 ).
    mo_assert->assert_equals( act = lv_count
                              exp = 3 ).
    cl_abap_unit_assert=>assert_subrc( ).
  ENDMETHOD.

  METHOD between.
    DATA lv_n TYPE i.

    cl_abap_unit_assert=>assert_number_between( lower  = 5
                                                upper  = 10
                                                number = lv_n ).
  ENDMETHOD.

  METHOD text.
    DATA lv_text TYPE string.

    cl_abap_unit_assert=>assert_text_matches( pattern = 'a.*'
                                              text    = lv_text ).
    cl_abap_unit_assert=>assert_char_cp( exp = 'a*'
                                         act = lv_text ).
    cl_abap_unit_assert=>assert_table_contains( line  = ls_row
                                                table = mt_rows ).
  ENDMETHOD.
ENDCLASS.
