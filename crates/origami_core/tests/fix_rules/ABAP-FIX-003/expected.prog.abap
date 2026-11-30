REPORT zfix_003.

TABLES t001.
PARAMETERS p_bukrs TYPE bukrs.
SELECT-OPTIONS s_date FOR sy-datum.

CLASS lcl_buffer DEFINITION.
  PUBLIC SECTION.
    CLASS-METHODS get_instance
      RETURNING VALUE(ro_instance) TYPE REF TO lcl_buffer.

    METHODS run.

    DATA mv_count TYPE i.

    CONSTANTS lc_max TYPE i VALUE 10 ##NO_TEXT.

    TYPES BEGIN OF ty_s.
      TYPES value TYPE i.
    TYPES: END OF ty_s.
ENDCLASS.


CLASS lcl_buffer IMPLEMENTATION.
  METHOD get_instance.
  ENDMETHOD.

  METHOD run.
    DATA lv_count TYPE i.
    DATA: lv_name TYPE string,
          lv_text TYPE string.
    DATA: lv_empty TYPE i,.
    DATA ##NEEDED: lv_pragma TYPE i.
    DATA: ##NEEDED lv_pragma2 TYPE i.
    DATA lv_tail TYPE i ##NEEDED.
    DATA " comment on declaration
    lo_item TYPE REF TO lcl_buffer.
    DATA " the keyword already has a comment
    lv_other TYPE i.

    CLEAR lv_count.
    CLEAR lv_name:.
    WRITE /10 lv_text.
    WRITE / lv_text.
    lv_count = 1.
    lv_text = 'text'.
    FIELD-SYMBOLS <ls_any> TYPE any.
    CALL METHOD lcl_buffer=>get_instance
      RECEIVING ro_instance = lo_item.
    lo_item->run:( ).
    SELECT: a, b FROM zitems INTO TABLE @DATA(lt_rows).
    PERFORM do_it.
    MESSAGE 'done' TYPE 'S'.
  ENDMETHOD.
ENDCLASS.

FORM do_it.
  DATA lv_in_form TYPE i.
ENDFORM.

" a structure over several statements: only the first and the last chain of one are rewritten
TYPES BEGIN OF ty_header.
  TYPES: id TYPE i.
  TYPES: name TYPE string.
TYPES: END OF ty_header.
TYPES ty_headers TYPE STANDARD TABLE OF ty_header WITH EMPTY KEY.

" an include inside: TYPES: BEGIN OF and TYPES: END OF stay, DATA: BEGIN OF does not
TYPES: BEGIN OF ty_item.
         INCLUDE TYPE ty_header.
  TYPES: qty TYPE i.
TYPES: END OF ty_item.

DATA BEGIN OF gs_status.  " state vector
       INCLUDE STRUCTURE vimstatus.
DATA: END OF gs_status.

" a structure in one chain keeps the level at 0
DATA: BEGIN OF gs_pair,
        a TYPE i,
        b TYPE i,
      END OF gs_pair.
DATA gv_after TYPE i.
