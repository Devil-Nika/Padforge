# padlink: mapeo SDL del Pro Controller 2 (GL/GR como paletas, Captura como botón extra)
# para juegos con SDL anterior a la compatibilidad con Switch 2.
_padlink_map='030000007e0500006920000001010000,Nintendo Switch 2 Pro Controller,a:b0,b:b1,x:b3,y:b4,back:b9,guide:b11,start:b10,leftstick:b12,rightstick:b13,leftshoulder:b5,rightshoulder:b6,dpup:h0.1,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,leftx:a0,lefty:a1,rightx:a2,righty:a3,lefttrigger:b7,righttrigger:b8,misc1:b16,paddle1:b15,paddle2:b14,platform:Linux,'
case "${SDL_GAMECONTROLLERCONFIG:-}" in
  *030000007e0500006920000001010000*) ;;
  "") export SDL_GAMECONTROLLERCONFIG="$_padlink_map" ;;
  *) export SDL_GAMECONTROLLERCONFIG="$SDL_GAMECONTROLLERCONFIG
$_padlink_map" ;;
esac
unset _padlink_map
