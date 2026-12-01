REPORT zfix_010.

CLASS lcl_reader DEFINITION.
  PUBLIC SECTION.
    METHODS constructor
      IMPORTING iv_path TYPE string OPTIONAL
                iv_mode TYPE c      OPTIONAL.
ENDCLASS.


CLASS lcl_file_writer DEFINITION.
  PUBLIC SECTION.
    METHODS constructor
      IMPORTING iv_path TYPE string
                iv_mode TYPE c.
ENDCLASS.


CLASS lcl_node DEFINITION.
  PUBLIC SECTION.
    METHODS constructor
      IMPORTING io_parent TYPE REF TO lcl_node OPTIONAL.
ENDCLASS.


CLASS lcl_factory DEFINITION.
  PUBLIC SECTION.
    DATA mo_log TYPE REF TO lcl_reader.

    METHODS build
      IMPORTING iv_path   TYPE string
                io_parent TYPE REF TO lcl_node.

    METHODS build_all
      IMPORTING it_keys TYPE string_table.
ENDCLASS.


CLASS lcl_reader IMPLEMENTATION.
  METHOD constructor.
  ENDMETHOD.
ENDCLASS.


CLASS lcl_file_writer IMPLEMENTATION.
  METHOD constructor.
  ENDMETHOD.
ENDCLASS.


CLASS lcl_node IMPLEMENTATION.
  METHOD constructor.
  ENDMETHOD.
ENDCLASS.


CLASS lcl_factory IMPLEMENTATION.
  METHOD build.
    DATA lo_reader  TYPE REF TO lcl_reader.
    DATA lo_writer  TYPE REF TO lcl_file_writer.
    DATA lo_second  TYPE REF TO lcl_reader.
    DATA lo_node    TYPE REF TO lcl_node.
    DATA lo_dynamic TYPE REF TO object.
    DATA lv_class   TYPE string VALUE `LCL_READER`.

    " rewritten: a local variable that nothing else reads
    lo_reader = NEW #( ).
    lo_writer = NEW lcl_file_writer( iv_path = iv_path
                                     iv_mode = 'A' ).
    lo_second = NEW #( iv_path = iv_path ) ##NEEDED.
    lo_node = NEW #( io_parent = io_parent ).
    CREATE OBJECT: lo_second.

    " kept: not local, dynamic, EXCEPTIONS, chains
    CREATE OBJECT mo_log.
    CREATE OBJECT io_parent.
    CREATE OBJECT lo_dynamic TYPE (lv_class).
    CREATE OBJECT lo_dynamic TYPE lcl_reader EXCEPTIONS OTHERS = 1.
    CREATE OBJECT: lo_reader, lo_second.
  ENDMETHOD.

  METHOD build_all.
    DATA lo_item TYPE REF TO lcl_reader.
    DATA lo_node TYPE REF TO lcl_node.
    DATA lo_late TYPE REF TO lcl_reader.
    DATA lv_key  TYPE string.

    " kept: in a loop, used before, the target as a parameter, in a TRY block
    LOOP AT it_keys INTO lv_key.
      CREATE OBJECT lo_item EXPORTING iv_path = lv_key.
    ENDLOOP.
    IF lo_node IS INITIAL.
      CREATE OBJECT lo_node.
    ENDIF.
    lo_late = NEW #( iv_path = lv_key ).
    TRY.
        CREATE OBJECT lo_late.
      CATCH cx_root.
        RETURN.
    ENDTRY.
  ENDMETHOD.
ENDCLASS.

FORM make_reader USING iv_path TYPE string.
  DATA lo_form TYPE REF TO lcl_reader.

  lo_form = NEW #( iv_path = iv_path ).
ENDFORM.

START-OF-SELECTION.
  DATA go_global TYPE REF TO lcl_reader.
  CREATE OBJECT go_global.
