REPORT zfix_032.

" compute the total
lv_total = lv_net + lv_tax.

" heading ----
lv_x = 1.

" ----
"    first
"    second line of the run
lv_y = 2.

"  x
" text
lv_z = 3.

" a run in front of a statement inside a method
CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    " The text stands in column 1
    " and the formatter indents it
    DATA lv_a TYPE i.

    " a line of text, a separator and a number 42 follow
    " ------------------------------------------------
    lv_a = 1.
  ENDMETHOD.
ENDCLASS.

* kept: commented-out code
*    lo_contract_exp->assert_equals( lo_contract_act ).
lv_a = 1.
* call run(
lv_a = 2.
* lv_b = 3.
* the text stays with it
lv_a = 4.

* kept: generated lines
*&---------------------------------------------------------------------*
*&      Form  create_fieldcat
*&---------------------------------------------------------------------*
lv_a = 5.
*"  IMPORTING
*"     VALUE(IV_NAME) TYPE  STRING
lv_a = 6.
* <SIGNATURE>----------------------------------------------------------
lv_a = 7.

* kept: a tab, and a line inside a statement
*	text with a tab
lv_a = 8.
lv_b = 1
  +
* inside the statement
  2.

DEFINE macro.
* text in a macro body
  lv_c = &1.
END-OF-DEFINITION.

" a comment line at the end of the file
