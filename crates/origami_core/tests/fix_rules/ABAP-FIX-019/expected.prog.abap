REPORT zfix_019.

CLASS ltcl_rc DEFINITION FINAL FOR TESTING RISK LEVEL HARMLESS DURATION SHORT.
  PRIVATE SECTION.
    DATA mt_rows TYPE STANDARD TABLE OF i WITH EMPTY KEY.

    METHODS found FOR TESTING.
    METHODS kept  FOR TESTING.
ENDCLASS.


CLASS ltcl_rc IMPLEMENTATION.
  METHOD found.
    READ TABLE mt_rows INDEX 1 TRANSPORTING NO FIELDS.

    " rewritten: exp = 0 goes, any other number stays
    cl_abap_unit_assert=>assert_subrc( ).
    cl_abap_unit_assert=>assert_subrc( exp = 4 ).
    cl_abap_unit_assert=>assert_subrc( exp = 4
                                       msg = 'not found' ).
    cl_abap_unit_assert=>assert_subrc( exp = 00 ).
    cl_abap_unit_assert=>assert_subrc( ).
    cl_abap_unit_assert=>assert_subrc( EXPORTING quit = if_abap_unit_constant=>quit-no ).
    cl_abap_unit_assert=>assert_subrc( exp   = 16
                                       level = if_abap_unit_constant=>severity-low ).
    cl_abap_unit_assert=>assert_subrc( ) ##NEEDED.
  ENDMETHOD.

  METHOD kept.
    DATA lc_not_found TYPE i VALUE 4.
    DATA lv_subrc     TYPE i.

    " exp not a number, a number of type p, a call in msg, another field
    cl_abap_unit_assert=>assert_equals( act = sy-subrc
                                        exp = lc_not_found ).
    cl_abap_unit_assert=>assert_equals( act = sy-subrc
                                        exp = 3000000000 ).
    cl_abap_unit_assert=>assert_equals( act = sy-subrc
                                        exp = '4' ).
    cl_abap_unit_assert=>assert_equals( act = sy-subrc
                                        exp = 0
                                        msg = get_text( ) ).
    cl_abap_unit_assert=>assert_equals( act = sy-tabix
                                        exp = 1 ).
    cl_abap_unit_assert=>assert_equals( act = lv_subrc
                                        exp = 0 ).
    " other parameters, not standalone, a chain, comments on removed tokens
    cl_abap_unit_assert=>assert_equals( act = sy-subrc
                                        exp = 0
                                        tol = 1 ).
    lv_subrc = cl_abap_unit_assert=>assert_equals( act = sy-subrc
                                                   exp = 0 ).
    cl_abap_unit_assert=>assert_equals( act = sy-subrc exp = 0 ), foo.
    cl_abap_unit_assert=>assert_equals(
*     msg = 'old'
                                        act = sy-subrc
                                        exp = 0 ).
    cl_abap_unit_assert=>assert_equals( act = sy-subrc " the value
                                        exp = 0 ).
    mo_assert->assert_equals( act = sy-subrc
                              exp = 0 ).
  ENDMETHOD.
ENDCLASS.
