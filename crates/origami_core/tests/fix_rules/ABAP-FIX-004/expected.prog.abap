REPORT zfix_004.

TYPES: BEGIN OF ty_result,
         date TYPE d,
         text TYPE string,
       END OF ty_result.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    DATA text    TYPE string.
    DATA mo_peer TYPE REF TO lcl_demo.

    CLASS-DATA gv_max TYPE i.

    METHODS run
      IMPORTING iv_year          TYPE i
      EXPORTING ev_start         TYPE c
      RETURNING VALUE(rs_result) TYPE ty_result.

    METHODS get_next_date
      IMPORTING iv_year        TYPE i
      RETURNING VALUE(rv_date) TYPE d.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD get_next_date.
  ENDMETHOD.

  METHOD run.
    DATA lv_count  TYPE i.
    DATA lv_name   TYPE string.
    DATA lv_to     TYPE i.
    DATA lv_code   TYPE c LENGTH 6.
    DATA lv_offset TYPE i.
    DATA lv_length TYPE i.
    DATA lo_source TYPE REF TO object.
    DATA lo_dest   TYPE REF TO lcl_demo.
    DATA lr_data   TYPE REF TO i.
    DATA lt_tab    TYPE STANDARD TABLE OF ty_result WITH EMPTY KEY.
    FIELD-SYMBOLS <ls_line>  TYPE ty_result.
    FIELD-SYMBOLS <lv_total> TYPE i.

    " the included forms
    lv_count = 1.
    rs_result-text = iv_year.
    lv_code = lv_name.
    lo_dest ?= lo_source.
    rs_result-date = get_next_date( iv_year = iv_year ).
    ev_start+4(2) = '12'.
    lo_dest->text = 'Payload'(111).
    lv_count = lines( lt_tab ).
    lv_name = lt_tab[ 1 ]-text.
    rs_result-text = |year { iv_year }|.
    lv_count = lcl_demo=>gv_max.
    lv_name = lo_dest->mo_peer->text.
    lv_count = lr_data->*.
    lr_data->* = <lv_total>.
    lv_count = -1.
    lv_name+lv_offset(lv_length) = lv_code.
    lv_name(*) = lv_code.
    MOVE: lv_count TO lv_offset.
    " chains whose colon follows MOVE
    lv_offset = lv_count.
    lv_count = lv_length.
    lv_code = lv_name.
    lo_dest ?= lo_source.
    lv_count = lines( lt_tab ).
    lv_offset = lv_count. " the comment behind a comma stays behind the period
    lv_count = lv_length. " and the one behind the last element
    lv_length = lv_count.

    " pragmas and comments near the anchors
    lv_offset = lv_count ##NEEDED.
    lv_length = lv_count ##NEEDED.
    " the leading comment stays in front of the statement
    rs_result-date = <ls_line>-date. " the comment after the period stays
    lv_offset = lv_count " the comment of TO moves to the source
      " and the comment after the target
      .
    lv_code = lv_name. " one more

    " forms that stay as written
    MOVE EXACT: lv_name TO lv_code, lv_name TO lv_code.
    MOVE lv_count TO: lv_offset, lv_length.
    MOVE: lv_count TO lv_offset, EXACT lv_name TO lv_code.
    MOVE: lv_count TO lv_offset, lv_name TO lt_tab[ 1 ]-text.
    MOVE: lv_count TO lv_offset, lv_name TO lv_code ##NEEDED.
    MOVE: lv_count TO lv_offset, " the comment
          lv_length " of the source
            TO lv_count.
    MOVE EXACT lv_name TO lv_code.
    MOVE lv_name TO lv_code PERCENTAGE 50.
    MOVE lv_name TO lt_tab[ 1 ]-text.
    MOVE lv_name TO lo_dest->get_peer( )->text.
    MOVE lv_name TO ##NEEDED lv_code.
    MOVE lv_count TO DATA(lv_new).
    MOVE lv_count TO 1.
    MOVE lv_count TO -1.
    MOVE to TO lv_count.
    MOVE lv_count TO to.
    MOVE lv_name " the comment of the source
      TO lv_code.
    MOVE " the comment of MOVE
      lv_name TO lv_code.
    MOVE-CORRESPONDING rs_result TO lt_tab.
    lv_code = lv_name.
  ENDMETHOD.
ENDCLASS.

DEFINE move_it.
  MOVE &1 TO &2.
END-OF-DEFINITION.

START-OF-SELECTION.
  DATA(go_demo) = NEW lcl_demo( ).
  lcl_demo=>gv_max = 5.
  sy-subrc = 'X'.
  move_it 1 lcl_demo=>gv_max.
