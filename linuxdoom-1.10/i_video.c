// Emacs style mode select   -*- C++ -*-
//-----------------------------------------------------------------------------
//
// $Id:$
//
// Copyright (C) 1993-1996 by id Software, Inc.
//
// This source is available for distribution and/or modification
// only under the terms of the DOOM Source Code License as
// published by id Software. All rights reserved.
//
// The source is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// FITNESS FOR A PARTICULAR PURPOSE. See the DOOM Source Code License
// for more details.
//
// $Log:$
//
// DESCRIPTION:
//	DOOM graphics and input through SDL2.
//	The game draws into its own 320x200, 8-bit framebuffer
//	(screens[0]). Each frame that buffer is run through the
//	current palette and handed to SDL, which scales it to
//	the window.
//
//-----------------------------------------------------------------------------

static const char
rcsid[] = "$Id: i_x.c,v 1.6 1997/02/03 22:45:10 b1 Exp $";

#include <stdlib.h>
#include <stdio.h>
#include <string.h>

#include <SDL.h>

#include "doomstat.h"
#include "i_system.h"
#include "i_video.h"
#include "v_video.h"
#include "m_argv.h"
#include "d_main.h"

#include "doomdef.h"


// DOOM was drawn for a 4:3 monitor, so its 320x200 pixels are not square.
// The picture is presented as 320x240 to keep the original proportions.
#define ASPECT_WIDTH	SCREENWIDTH
#define ASPECT_HEIGHT	240

// The framebuffer is first enlarged by whole numbers with hard pixel
// edges, then smoothly fitted to the window. This keeps pixels crisp
// without the uneven rows that a direct 200 -> 240 stretch would give.
#define UPSCALE_X	5
#define UPSCALE_Y	6

static SDL_Window*	window;
static SDL_Renderer*	renderer;
static SDL_Texture*	frametexture;	// 320x200, updated every frame
static SDL_Texture*	scaledtexture;	// whole-number enlargement, may be NULL

// The current palette in the pixel format of frametexture,
// and the converted frame.
static Uint32		palette32[256];
static Uint32		framepixels[SCREENWIDTH*SCREENHEIGHT];

static boolean		graphicsup;

extern int		usemouse;
static boolean		mouseactive;
static int		mousebuttonstate;


//
//  Translates an SDL key into a DOOM key code.
//  Returns 0 for keys the game has no use for.
//
static int xlatekey(SDL_Keycode sym)
{
    switch (sym)
    {
      case SDLK_LEFT:		return KEY_LEFTARROW;
      case SDLK_RIGHT:		return KEY_RIGHTARROW;
      case SDLK_DOWN:		return KEY_DOWNARROW;
      case SDLK_UP:		return KEY_UPARROW;
      case SDLK_ESCAPE:		return KEY_ESCAPE;
      case SDLK_RETURN:
      case SDLK_KP_ENTER:	return KEY_ENTER;
      case SDLK_TAB:		return KEY_TAB;
      case SDLK_F1:		return KEY_F1;
      case SDLK_F2:		return KEY_F2;
      case SDLK_F3:		return KEY_F3;
      case SDLK_F4:		return KEY_F4;
      case SDLK_F5:		return KEY_F5;
      case SDLK_F6:		return KEY_F6;
      case SDLK_F7:		return KEY_F7;
      case SDLK_F8:		return KEY_F8;
      case SDLK_F9:		return KEY_F9;
      case SDLK_F10:		return KEY_F10;
      case SDLK_F11:		return KEY_F11;
      case SDLK_F12:		return KEY_F12;

      case SDLK_BACKSPACE:
      case SDLK_DELETE:		return KEY_BACKSPACE;

      case SDLK_PAUSE:		return KEY_PAUSE;

      case SDLK_KP_EQUALS:
      case SDLK_KP_PLUS:
      case SDLK_EQUALS:		return KEY_EQUALS;

      case SDLK_KP_MINUS:
      case SDLK_MINUS:		return KEY_MINUS;

      case SDLK_LSHIFT:
      case SDLK_RSHIFT:		return KEY_RSHIFT;

      case SDLK_LCTRL:
      case SDLK_RCTRL:		return KEY_RCTRL;

      case SDLK_LALT:
      case SDLK_RALT:		return KEY_RALT;

      default:
	break;
    }

    // Printable keys arrive as lower case ASCII, which is what DOOM expects.
    if (sym >= SDLK_SPACE && sym <= '~')
    {
	if (sym >= 'A' && sym <= 'Z')
	    sym = sym - 'A' + 'a';
	return (int)sym;
    }

    return 0;
}


void I_ShutdownGraphics(void)
{
    if (!graphicsup)
	return;
    graphicsup = false;

    SDL_SetRelativeMouseMode(SDL_FALSE);

    if (scaledtexture)
	SDL_DestroyTexture(scaledtexture);
    if (frametexture)
	SDL_DestroyTexture(frametexture);
    if (renderer)
	SDL_DestroyRenderer(renderer);
    if (window)
	SDL_DestroyWindow(window);

    scaledtexture = frametexture = NULL;
    renderer = NULL;
    window = NULL;

    SDL_QuitSubSystem(SDL_INIT_VIDEO);
}



//
// I_StartFrame
//
void I_StartFrame (void)
{
    // er?

}


static int I_MouseButtonBit(int button)
{
    switch (button)
    {
      case SDL_BUTTON_LEFT:	return 1;
      case SDL_BUTTON_RIGHT:	return 2;
      case SDL_BUTTON_MIDDLE:	return 4;
      default:			return 0;
    }
}


//
// I_StartTic
// Collects everything SDL has queued since the last tic
//  and passes it on as DOOM events.
//
void I_StartTic (void)
{
    SDL_Event	sdlevent;
    event_t	event;
    int		key;
    int		mousedx = 0;
    int		mousedy = 0;
    boolean	mousechanged = false;

    if (!graphicsup)
	return;

    while (SDL_PollEvent(&sdlevent))
    {
	switch (sdlevent.type)
	{
	  case SDL_QUIT:
	    I_Quit ();
	    break;

	  case SDL_KEYDOWN:
	    // The game tracks held keys itself.
	    if (sdlevent.key.repeat)
		break;
	    key = xlatekey(sdlevent.key.keysym.sym);
	    if (key)
	    {
		event.type = ev_keydown;
		event.data1 = key;
		event.data2 = event.data3 = 0;
		D_PostEvent(&event);
	    }
	    break;

	  case SDL_KEYUP:
	    key = xlatekey(sdlevent.key.keysym.sym);
	    if (key)
	    {
		event.type = ev_keyup;
		event.data1 = key;
		event.data2 = event.data3 = 0;
		D_PostEvent(&event);
	    }
	    break;

	  case SDL_MOUSEBUTTONDOWN:
	    if (mouseactive)
	    {
		mousebuttonstate |= I_MouseButtonBit(sdlevent.button.button);
		mousechanged = true;
	    }
	    break;

	  case SDL_MOUSEBUTTONUP:
	    if (mouseactive)
	    {
		mousebuttonstate &= ~I_MouseButtonBit(sdlevent.button.button);
		mousechanged = true;
	    }
	    break;

	  case SDL_MOUSEMOTION:
	    if (mouseactive)
	    {
		mousedx += sdlevent.motion.xrel;
		mousedy += sdlevent.motion.yrel;
		mousechanged = true;
	    }
	    break;

	  default:
	    break;
	}
    }

    // The game keeps only the latest mouse event of a tic,
    //  so all motion since the last tic goes out as one event.
    if (mousechanged)
    {
	event.type = ev_mouse;
	event.data1 = mousebuttonstate;
	event.data2 = mousedx << 2;
	event.data3 = -mousedy << 2;
	D_PostEvent(&event);
    }
}


//
// I_UpdateNoBlit
//
void I_UpdateNoBlit (void)
{
    // what is this?
}

//
// I_FinishUpdate
//
void I_FinishUpdate (void)
{

    static int	lasttic;
    int		tics;
    int		i;
    byte*	src;

    if (!graphicsup)
	return;

    // draws little dots on the bottom of the screen
    if (devparm)
    {

	i = I_GetTime();
	tics = i - lasttic;
	lasttic = i;
	if (tics > 20) tics = 20;

	for (i=0 ; i<tics*2 ; i+=2)
	    screens[0][ (SCREENHEIGHT-1)*SCREENWIDTH + i] = 0xff;
	for ( ; i<20*2 ; i+=2)
	    screens[0][ (SCREENHEIGHT-1)*SCREENWIDTH + i] = 0x0;

    }

    // Run the 8-bit frame through the palette.
    src = screens[0];
    for (i=0 ; i<SCREENWIDTH*SCREENHEIGHT ; i++)
	framepixels[i] = palette32[src[i]];

    SDL_UpdateTexture(frametexture, NULL, framepixels,
		      SCREENWIDTH*sizeof(Uint32));

    SDL_SetRenderDrawColor(renderer, 0, 0, 0, 255);
    SDL_RenderClear(renderer);

    if (scaledtexture)
    {
	SDL_SetRenderTarget(renderer, scaledtexture);
	SDL_RenderCopy(renderer, frametexture, NULL, NULL);
	SDL_SetRenderTarget(renderer, NULL);
	SDL_RenderCopy(renderer, scaledtexture, NULL, NULL);
    }
    else
	SDL_RenderCopy(renderer, frametexture, NULL, NULL);

    SDL_RenderPresent(renderer);
}


//
// I_ReadScreen
//
void I_ReadScreen (byte* scr)
{
    memcpy (scr, screens[0], SCREENWIDTH*SCREENHEIGHT);
}


//
// I_SetPalette
// Takes 256 RGB triples. The new colors show up with the next frame.
//
void I_SetPalette (byte* palette)
{
    int		i;
    Uint32	r;
    Uint32	g;
    Uint32	b;

    for (i=0 ; i<256 ; i++)
    {
	r = gammatable[usegamma][*palette++];
	g = gammatable[usegamma][*palette++];
	b = gammatable[usegamma][*palette++];
	palette32[i] = 0xff000000u | (r<<16) | (g<<8) | b;
    }
}


void I_InitGraphics(void)
{
    static int		firsttime=1;
    int			multiply;
    Uint32		windowflags;

    if (!firsttime)
	return;
    firsttime = 0;

    // Window size as a multiple of 320x240.
    multiply = 3;
    if (M_CheckParm("-1"))
	multiply = 1;
    if (M_CheckParm("-2"))
	multiply = 2;
    if (M_CheckParm("-3"))
	multiply = 3;
    if (M_CheckParm("-4"))
	multiply = 4;

    if (SDL_InitSubSystem(SDL_INIT_VIDEO) < 0)
	I_Error("Could not start SDL video: %s", SDL_GetError());

    windowflags = SDL_WINDOW_RESIZABLE | SDL_WINDOW_ALLOW_HIGHDPI;
    if (M_CheckParm("-fullscreen"))
	windowflags |= SDL_WINDOW_FULLSCREEN_DESKTOP;

    window = SDL_CreateWindow("DOOM",
			      SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED,
			      ASPECT_WIDTH*multiply, ASPECT_HEIGHT*multiply,
			      windowflags);
    if (!window)
	I_Error("Could not create a window: %s", SDL_GetError());

    renderer = SDL_CreateRenderer(window, -1, 0);
    if (!renderer)
	I_Error("Could not create a renderer: %s", SDL_GetError());

    // Keeps the 4:3 picture centered, with black bars,
    //  whatever shape the window is.
    SDL_RenderSetLogicalSize(renderer, ASPECT_WIDTH, ASPECT_HEIGHT);

    SDL_SetHint(SDL_HINT_RENDER_SCALE_QUALITY, "nearest");
    frametexture = SDL_CreateTexture(renderer,
				     SDL_PIXELFORMAT_ARGB8888,
				     SDL_TEXTUREACCESS_STREAMING,
				     SCREENWIDTH, SCREENHEIGHT);
    if (!frametexture)
	I_Error("Could not create the frame texture: %s", SDL_GetError());

    // Optional: without it the frame is stretched in one step.
    SDL_SetHint(SDL_HINT_RENDER_SCALE_QUALITY, "linear");
    scaledtexture = SDL_CreateTexture(renderer,
				      SDL_PIXELFORMAT_ARGB8888,
				      SDL_TEXTUREACCESS_TARGET,
				      SCREENWIDTH*UPSCALE_X,
				      SCREENHEIGHT*UPSCALE_Y);

    // Capture the mouse so turning is not stopped by the window edge.
    mouseactive = usemouse && !M_CheckParm("-nomouse");
    if (mouseactive)
	SDL_SetRelativeMouseMode(SDL_TRUE);
    else
	SDL_ShowCursor(SDL_DISABLE);

    graphicsup = true;
}
