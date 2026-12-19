iniciar-programa
    define-nueva-instruccion barre(n) como inicio
        mientras junto-a-zumbador hacer coge-zumbador;
        si si-es-cero(n) o frente-bloqueado entonces sal-de-instruccion;
        avanza;
        barre(precede(n));
    fin;
    inicia-ejecucion
        barre(4);
        apagate;
    termina-ejecucion
finalizar-programa
