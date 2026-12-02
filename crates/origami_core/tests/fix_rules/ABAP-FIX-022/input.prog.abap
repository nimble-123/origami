REPORT zfix_022.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lv_x TYPE i.
    DATA lv_percent TYPE string.
    DATA lt_items TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA ls_item TYPE i.

    " the second period of a statement
    lv_x = 1..
    lv_percent = '0.1'..

    " placeholders
    ...
    LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>).
      ...
    ENDLOOP.

    " an empty chain, with a comment line in front of it
    " next step
    :,.
    lv_x = 2.

    " the third period carries the comment and the first two are glued to it: all stay
    LOOP AT lt_items INTO ls_item.
      ... " handle the item
    ENDLOOP.

    " statements that are not empty
    ##NEEDED.
    lv_x = 3.
  ENDMETHOD.
ENDCLASS.

DEFINE placeholder.
  ..
END-OF-DEFINITION.

START-OF-SELECTION.
  NEW lcl_demo( )->run( )..
