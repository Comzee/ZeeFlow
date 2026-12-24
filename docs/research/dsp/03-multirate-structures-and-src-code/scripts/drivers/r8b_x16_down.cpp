// SPDX-License-Identifier: MIT
#include <stdio.h>
#include <math.h>
#include <vector>
#include "CDSPResampler.h"

// Level of frequency f in x (Kaiser window, beta 32), relative to full scale.
static double level( const std::vector< double >& x, size_t a, size_t n, double f, double fs )
{
	long double re = 0, im = 0, ws = 0;
	for( size_t k = 0; k < n; k++ )
	{
		const double u = 2.0 * k / ( n - 1 ) - 1.0;
		const double w = r8b :: besselI0( 32.0 * sqrt( 1.0 - u * u ));
		const long double p = 2.0L * 3.14159265358979323846264338327950288L * fmodl( (long double) f * k, fs ) / fs;
		re += w * x[ a + k ] * cosl( p ); im -= w * x[ a + k ] * sinl( p ); ws += w;
	}
	return( (double) ( 20.0L * log10l( 2.0L * sqrtl( re * re + im * im ) / ws )));
}

int main()
{
	const double fo = 44100.0; const double atts[] = { 206.91, 180.15, 136.45 };
	for( int m = 4; m <= 32; m *= 2 )
	for( int i = 0; i < 3; i++ )
	{
		const double fs = fo * m; const int no = 40000, n = no * m;
		double worst = -999, wf = 0;
		for( int j = 1; j <= m / 2; j++ )
		for( int s = -1; s <= 1; s += 2 )
		{
			const double g = j * fo + s * 21000.0; // Folds to 21 kHz.
			if( g >= fs / 2 ) continue;
			std::vector< double > in( n ), out( no );
			for( int k = 0; k < n; k++ ) in[ k ] = sin( (double) ( 2.0L * 3.14159265358979323846L * fmodl( (long double) g * k, fs ) / fs ));
			r8b :: CDSPResampler rs( fs, fo, 1024, 2.0, atts[ i ]);
			rs.oneshot( &in[ 0 ], n, &out[ 0 ], no );
			const double l = level( out, 10000, 20000, 21000.0, fo );
			if( l > worst ) { worst = l; wf = g; }
		}
		printf( "/%2d  ReqAtten %.2f  worst alias at 21 kHz %7.1f dB, from %.1f kHz\n", m, atts[ i ], worst, wf / 1000 );
	}
}
