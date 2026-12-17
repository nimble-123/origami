REPORT zfix_045.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    TYPES: BEGIN OF ty_item,
             id   TYPE i,
             kind TYPE c LENGTH 1,
           END OF ty_item,
           ty_items TYPE STANDARD TABLE OF ty_item WITH EMPTY KEY.

    DATA mt_items TYPE ty_items.

    METHODS run
      IMPORTING iv_id TYPE i.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    FIELD-SYMBOLS <ls_item> TYPE ty_item.

    " a free key
    ASSIGN mt_items[ id = iv_id ] TO <ls_item>.
    IF sy-subrc = 0.
      <ls_item>-kind = 'A'.
    ENDIF.

    ASSIGN mt_items[ id   = iv_id
                     kind = 'B' ] TO <ls_item>. " two components
    CHECK sy-subrc IS INITIAL.

    " an index, with an inline declaration
    ASSIGN me->mt_items[ 1 ] TO FIELD-SYMBOL(<ls_first>).
    IF sy-subrc <> 0.
      RETURN.
    ENDIF.
    READ TABLE mt_items INDEX lines( mt_items ) ASSIGNING <ls_item>.

    " forms that stay as written
    READ TABLE mt_items ASSIGNING <ls_item> WITH KEY id = iv_id BINARY SEARCH.
    READ TABLE mt_items INTO DATA(ls_copy) INDEX 1.
    READ TABLE mt_items TRANSPORTING NO FIELDS WITH KEY id = iv_id.
    READ TABLE mt_items ASSIGNING <ls_item> CASTING INDEX 1.
  ENDMETHOD.
ENDCLASS.
