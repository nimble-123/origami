REPORT zfix_014.

CLASS lcl_items DEFINITION.
  PUBLIC SECTION.
    TYPES: BEGIN OF ty_stat,
             count TYPE i,
           END OF ty_stat.
    DATA mt_items TYPE STANDARD TABLE OF string WITH EMPTY KEY.
    METHODS count RETURNING VALUE(rv_count) TYPE i.
    METHODS stat RETURNING VALUE(rs_stat) TYPE ty_stat.
ENDCLASS.

CLASS lcl_items IMPLEMENTATION.
  METHOD count.
    DESCRIBE TABLE mt_items LINES rv_count.
  ENDMETHOD.

  METHOD stat.
    DATA lt_items TYPE STANDARD TABLE OF string WITH EMPTY KEY.
    DATA lo_peer TYPE REF TO lcl_items.
    FIELD-SYMBOLS <lt_any> TYPE ANY TABLE.

    DESCRIBE TABLE lt_items LINES rs_stat-count.
    DESCRIBE TABLE lo_peer->mt_items LINES DATA(lv_peer).
    DESCRIBE TABLE <lt_any> LINES FINAL(lv_lines).
    DESCRIBE TABLE lt_items[] LINES rs_stat-count.
    DESCRIBE TABLE lt_items LINES rs_stat-count ##NEEDED.

    " kept: other additions, a system field as target, comments
    DESCRIBE TABLE lt_items KIND DATA(lv_kind) LINES rs_stat-count.
    DESCRIBE TABLE lt_items OCCURS rs_stat-count.
    DESCRIBE TABLE lt_items LINES sy-dbcnt.
    DESCRIBE TABLE lt_items " all items
      LINES rs_stat-count.
  ENDMETHOD.
ENDCLASS.

CLASS lcl_lines DEFINITION.
  PUBLIC SECTION.
    METHODS lines RETURNING VALUE(rv_lines) TYPE i.
    METHODS run.
ENDCLASS.

CLASS lcl_lines IMPLEMENTATION.
  METHOD lines.
    rv_lines = 1.
  ENDMETHOD.

  METHOD run.
    DATA lt_items TYPE STANDARD TABLE OF string WITH EMPTY KEY.
    DATA lv_count TYPE i.
    " kept: the class has a method of that name
    DESCRIBE TABLE lt_items LINES lv_count.
  ENDMETHOD.
ENDCLASS.

CLASS lcl_child DEFINITION INHERITING FROM lcl_items.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.

CLASS lcl_child IMPLEMENTATION.
  METHOD run.
    DATA lt_items TYPE STANDARD TABLE OF string WITH EMPTY KEY.
    DATA lv_count TYPE i.
    " kept: the class inherits
    DESCRIBE TABLE lt_items LINES lv_count.
  ENDMETHOD.
ENDCLASS.

FORM count_rows USING it_rows TYPE STANDARD TABLE CHANGING cv_count TYPE i.
  DESCRIBE TABLE it_rows LINES cv_count.
ENDFORM.

FUNCTION z_count_rows.
  DATA lt_rows TYPE STANDARD TABLE OF string WITH EMPTY KEY.
  DATA lv_count TYPE i.
  DESCRIBE TABLE lt_rows LINES lv_count.
ENDFUNCTION.

START-OF-SELECTION.
  DATA gt_rows TYPE STANDARD TABLE OF string WITH EMPTY KEY.
  DATA gv_rows TYPE i.
  " kept: outside a procedure
  DESCRIBE TABLE gt_rows LINES gv_rows.
