import rekarel.*;
class program {
  int f(n){if(iszero(n))return 2;return f(pred(n));}
  program(){iterate(f(4)){if(frontIsClear() && !facingWest())move();else turnleft();snapshot();}turnoff();}
}
