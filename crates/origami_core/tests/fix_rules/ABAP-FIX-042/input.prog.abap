REPORT zfix_042.

CLASS lcl_counter DEFINITION.
  PUBLIC SECTION.
    DATA mv_count TYPE i.
    DATA mv_max TYPE i.
    DATA mv_text TYPE string.
    DATA mt_rows TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    METHODS set_text IMPORTING iv_text TYPE string.
    METHODS count_up.
    METHODS constructor IMPORTING mv_max TYPE i.
    METHODS log.
ENDCLASS.

CLASS lcl_counter IMPLEMENTATION.
  METHOD set_text.
    me->mv_text = iv_text.
    IF me->mv_count > me->mv_max.
      me->log( ).
    ENDIF.
  ENDMETHOD.

  METHOD count_up.
    me->mv_count = me->mv_count + 1.
    DATA(lv_x) = me->mv_count.
    " kept: after IF, in the WHERE of a LOOP, a local of the name
    IF me->mv_count = 1.
      LOOP AT mt_rows INTO DATA(lv_row) WHERE table_line = me->mv_max.
      ENDLOOP.
    ENDIF.
    DATA mv_text TYPE string.
    mv_text = me->mv_text.
  ENDMETHOD.

  METHOD constructor.
    " kept: the parameter has the name of the member
    me->mv_max = mv_max.
  ENDMETHOD.

  METHOD log.
  ENDMETHOD.
ENDCLASS.

" kept: the interface is not in the file
CLASS lcl_other IMPLEMENTATION.
  METHOD zif_x~run.
    me->mv_text = `a`.
  ENDMETHOD.
ENDCLASS.
