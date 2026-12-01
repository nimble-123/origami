REPORT zfix_020.

CLASS lcl_texts DEFINITION.
  PUBLIC SECTION.
    DATA mv_base TYPE string.

    METHODS build
      IMPORTING iv_id          TYPE i
                is_key         TYPE zs_key
      RETURNING VALUE(rv_text) TYPE string.

    METHODS add_cell
      IMPORTING iv_cell TYPE string
      CHANGING  cv_html TYPE string.
ENDCLASS.


CLASS lcl_texts IMPLEMENTATION.
  METHOD build.
    DATA lv_name  TYPE string.
    DATA lv_id    TYPE string.
    DATA lv_text  TYPE string.
    DATA lv_url   TYPE string.
    DATA lv_key   TYPE string.
    DATA lv_x     TYPE string.
    DATA lv_a     TYPE string.
    DATA lv_b     TYPE string.
    DATA lv_c     TYPE string.
    DATA lt_lines TYPE string_table.
    DATA ls_date  TYPE zs_date.
    DATA lv_date  TYPE d.
    FIELD-SYMBOLS <ls_line> TYPE zs_line.
    FIELD-SYMBOLS <ls_a>    TYPE zs_line.
    FIELD-SYMBOLS <ls_b>    TYPE zs_line.

    " rewritten: literals, templates and data objects in one chain
    lv_text = |Name: { lv_name }|.
    lv_url = |{ mv_base }/items/{ lv_id }?x=1|.
    lv_key = |{ is_key-bukrs }\|{ is_key-belnr }|.
    lv_x = |a{ lv_b }c |.
    lv_x = |{ lv_a }-{ lv_b }|.
    lv_x = |{ lv_a }\n| && 'b'.
    lv_x = |a\\b\{c\}{ <ls_line>-name }{ 'Total'(001) }|.
    lv_x = |first { lv_a }second { lv_b }|.
    APPEND |line{ lv_a }| TO lt_lines.
    rv_text = |{ mv_base }:{ lv_name }|.
    lv_x = |it's { lv_a }it's|.
    lv_x = |{ <ls_line>-x }:{ <ls_line>-y }|.
    lv_x = |{ ls_date-year }-{ ls_date-month }|.
    lv_x = |{ lv_a }{ lv_b }{ lv_c }|. " blanks of a character literal go

    " kept: no text literal, a call, two fallible data objects, text only,
    " the literal operator, ABAP SQL, a chain inside a template
    lv_x = lv_a && lv_b.
    lv_x = 'x' && lo_obj->get( ).
    lv_x = <ls_a>-x && ':' && <ls_b>-y.
    lv_x = lv_date+0(4) && '-' && lv_date+4(2).
    lv_x = `abc` && `def`.
    lv_x = 'a' & 'b' && lv_c.
    lv_x = |{ lv_a }| && |{ lv_b && 'x' }|.
    SELECT carrid && '_' && carrname AS name FROM scarr INTO TABLE @DATA(lt_names).
    DELETE lt_lines WHERE table_line = 'x' && lv_a.
  ENDMETHOD.

  METHOD add_cell.
    cv_html = |{ cv_html }<td>{ iv_cell }</td>|.
  ENDMETHOD.
ENDCLASS.
