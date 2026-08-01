// CACHE-202 differential scan fixture: baseline formatting.
	#include <cstdio>


  #define SCALE 2


int accumulate(int a,
               int b)
{
	int total = a  +  b;

	return total*SCALE;
}

int describe( int value )
{
    if ( value > 0 )
    {
        return 1;
    }

    return 0;
}

int main() { int result = accumulate( 2, 3 ); return describe( result ); }
