/ Rhodium VM demo
/ Draws a diagonal line on the display and shows the position as a number.

define X_PORT      %pixel_x
define Y_PORT      %pixel_y
define DRAW_PORT   %draw_pixel
define PUSH_PORT   %buffer_screen
define NUMBER_PORT %show_number

    ldi $1, 0              / position counter
    ldi $2, 31             / last position
    ldi $7, 0              / running total

.loop
    pst $1, X_PORT
    pst $1, Y_PORT
    pst $1, DRAW_PORT
    pst $1, PUSH_PORT
    pst $1, NUMBER_PORT
    mst $1, 0              / latest position goes into RAM
    add $7, $7, $1
    mst $7, 1              / running total goes into RAM
    cmp $1, $2
    brc z, .done
    inc $1, $1
    jid .loop

.done
    mld $3, 0
    mld $4, 1
    hlt
