REPORT zfix_004.

TYPES: BEGIN OF ty_result,
         date TYPE d,
         text TYPE string,
       END OF ty_result.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    DATA text TYPE string.
    DATA mo_peer TYPE REF TO lcl_demo.
    CLASS-DATA gv_max TYPE i.
    METHODS run IMPORTING iv_year TYPE i
                EXPORTING ev_start TYPE c
                RETURNING VALUE(rs_result) TYPE ty_result.
    METHODS get_next_date IMPORTING iv_year TYPE i
                          RETURNING VALUE(rv_date) TYPE d.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD get_next_date.
  ENDMETHOD.

  METHOD run.
    DATA lv_count TYPE i.
    DATA lv_name TYPE string.
    DATA lv_to TYPE i.
    DATA lv_code TYPE c LENGTH 6.
    DATA lv_offset TYPE i.
    DATA lv_length TYPE i.
    DATA lo_source TYPE REF TO object.
    DATA lo_dest TYPE REF TO lcl_demo.
    DATA lr_data TYPE REF TO i.
    DATA lt_tab TYPE STANDARD TABLE OF ty_result WITH EMPTY KEY.
    FIELD-SYMBOLS <ls_line> TYPE ty_result.
    FIELD-SYMBOLS <lv_total> TYPE i.

    " the included forms
    MOVE 1 TO lv_count.
    MOVE iv_year TO rs_result-text.
    move lv_name to lv_code.
    MOVE lo_source ?TO lo_dest.
    MOVE get_next_date( iv_year = iv_year ) TO rs_result-date.
    MOVE '12' TO ev_start+4(2).
    MOVE 'Payload'(111) TO lo_dest->text.
    MOVE lines( lt_tab ) TO lv_count.
    MOVE lt_tab[ 1 ]-text TO lv_name.
    MOVE |year { iv_year }| TO rs_result-text.
    MOVE lcl_demo=>gv_max TO lv_count.
    MOVE lo_dest->mo_peer->text TO lv_name.
    MOVE lr_data->* TO lv_count.
    MOVE <lv_total> TO lr_data->*.
    MOVE -1 TO lv_count.
    MOVE lv_code TO lv_name+lv_offset(lv_length).
    MOVE lv_code TO lv_name(*).
    MOVE: lv_count TO lv_offset.
    " chains whose colon follows MOVE
    MOVE: lv_count TO lv_offset, lv_length TO lv_count.
    MOVE: lv_name TO lv_code, lo_source ?TO lo_dest, lines( lt_tab ) TO lv_count.
    MOVE: lv_count TO lv_offset, " the comment behind a comma stays behind the period
          lv_length TO lv_count. " and the one behind the last element
    MOVE lv_count
      TO
      lv_length.

    " pragmas and comments near the anchors
    MOVE lv_count ##NEEDED TO lv_offset.
    MOVE lv_count TO lv_length ##NEEDED.
    " the leading comment stays in front of the statement
    MOVE <ls_line>-date TO rs_result-date. " the comment after the period stays
    MOVE lv_count TO " the comment of TO moves to the source
      lv_offset
      " and the comment after the target
      .
    MOVE lv_name TO lv_code. " one more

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
  MOVE 5 TO lcl_demo=>gv_max.
  MOVE 'X' TO sy-subrc.
  move_it 1 lcl_demo=>gv_max.
