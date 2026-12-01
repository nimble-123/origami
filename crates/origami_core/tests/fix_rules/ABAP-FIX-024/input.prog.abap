REPORT zfix_024.

TYPES: BEGIN OF ty_line,
         id TYPE i,
       END OF ty_line.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run IMPORTING iv_id TYPE i
                EXPORTING ev_result TYPE i
                          ev_text TYPE string
                          ev_max TYPE i.
    METHODS tidy EXPORTING ev_result TYPE i.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lv_count TYPE i.
    DATA lv_text TYPE string.
    DATA lv_max TYPE i VALUE 5.
    DATA lv_zero TYPE i VALUE IS INITIAL.
    DATA ls_line TYPE ty_line.
    DATA lt_items TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA: lv_a TYPE i, lv_b TYPE i.

    " the whole statement is removed
    CLEAR lv_count.
    CLEAR: lv_text.
    CLEAR lv_zero.
    CLEAR: lv_a, lv_b.
    " elements of a chain: the run in the middle and at the end
    CLEAR: ev_result, lv_text, lv_max.
    CLEAR: ev_text, lt_items, lv_max, ev_max.
    CLEAR: ev_text, lt_items, ev_max, lv_a, lv_b.
    CLEAR: lv_text, ev_result.
    CLEAR ev_result.

    " kept: a structure that is assigned to next, a variable with VALUE
    CLEAR ls_line.
    ls_line-id = 1.
    lv_count = lines( lt_items ).
    CLEAR lv_count.
    CLEAR ev_max.
    CLEAR lv_max.
  ENDMETHOD.

  METHOD tidy.
    DATA lv_x TYPE i.
    DATA lv_y TYPE i.
    CLEAR: lv_x, lv_y. " a comment on the statement
    CLEAR: ev_result, lv_x, " a comment on the comma
           lv_y.
    CLEAR lv_x ##NEEDED.
    CLEAR lv_x WITH 1.
    CLEAR ev_result.
    lv_x = 1.
    CLEAR lv_y.
  ENDMETHOD.
ENDCLASS.

FORM tidy_form.
  DATA lv_a TYPE i.
  CLEAR lv_a.
  lv_a = 1.
ENDFORM.

DEFINE clear_it.
  CLEAR &1.
END-OF-DEFINITION.

START-OF-SELECTION.
  DATA gv_a TYPE i.
  CLEAR gv_a.
