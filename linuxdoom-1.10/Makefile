################################################################
#
# DOOM, built against SDL2.
#
# Needs SDL2 and its sdl2-config script on the PATH:
#   macOS:          brew install sdl2
#   Debian/Ubuntu:  apt-get install libsdl2-dev
#
################################################################
CC ?= cc
SDL_CONFIG ?= sdl2-config

# The code predates C99: it relies on signed overflow wrapping, on
# plain char being signed, and on type punning through pointer casts.
# CFLAGS can be replaced from the command line; the flags the code
# depends on are kept apart so that they always apply.
CFLAGS ?= -O2 -g
DOOM_CFLAGS = -std=gnu99 -Wall -fwrapv -fsigned-char -fno-strict-aliasing \
	-DNORMALUNIX $(shell $(SDL_CONFIG) --cflags)
LIBS = $(shell $(SDL_CONFIG) --libs) -lm

# Music needs SDL2_mixer. It is used when its header is installed next
# to SDL2's; build with MUSIC=0 to leave it out, or MUSIC=1 to insist.
MUSIC ?= $(shell test -f "`$(SDL_CONFIG) --prefix`/include/SDL2/SDL_mixer.h" \
	&& echo 1 || echo 0)
ifeq ($(MUSIC),1)
DOOM_CFLAGS += -DHAVE_SDL_MIXER
LIBS += -lSDL2_mixer
else ifeq ($(origin MUSIC),file)
$(info SDL2_mixer was not found: building without music.)
endif

# subdirectory for objects
O=build

# not too sophisticated dependency
OBJS=				\
		$(O)/doomdef.o		\
		$(O)/doomstat.o		\
		$(O)/dstrings.o		\
		$(O)/i_system.o		\
		$(O)/i_sound.o		\
		$(O)/i_music.o		\
		$(O)/i_video.o		\
		$(O)/i_net.o			\
		$(O)/tables.o			\
		$(O)/f_finale.o		\
		$(O)/f_wipe.o 		\
		$(O)/d_main.o			\
		$(O)/d_net.o			\
		$(O)/d_items.o		\
		$(O)/g_game.o			\
		$(O)/m_menu.o			\
		$(O)/m_misc.o			\
		$(O)/m_argv.o  		\
		$(O)/m_bbox.o			\
		$(O)/m_fixed.o		\
		$(O)/m_swap.o			\
		$(O)/m_cheat.o		\
		$(O)/m_random.o		\
		$(O)/am_map.o			\
		$(O)/p_ceilng.o		\
		$(O)/p_doors.o		\
		$(O)/p_enemy.o		\
		$(O)/p_floor.o		\
		$(O)/p_inter.o		\
		$(O)/p_lights.o		\
		$(O)/p_map.o			\
		$(O)/p_maputl.o		\
		$(O)/p_plats.o		\
		$(O)/p_pspr.o			\
		$(O)/p_setup.o		\
		$(O)/p_sight.o		\
		$(O)/p_spec.o			\
		$(O)/p_switch.o		\
		$(O)/p_mobj.o			\
		$(O)/p_telept.o		\
		$(O)/p_tick.o			\
		$(O)/p_saveg.o		\
		$(O)/p_user.o			\
		$(O)/r_bsp.o			\
		$(O)/r_data.o			\
		$(O)/r_draw.o			\
		$(O)/r_main.o			\
		$(O)/r_plane.o		\
		$(O)/r_segs.o			\
		$(O)/r_sky.o			\
		$(O)/r_things.o		\
		$(O)/w_wad.o			\
		$(O)/wi_stuff.o		\
		$(O)/v_video.o		\
		$(O)/st_lib.o			\
		$(O)/st_stuff.o		\
		$(O)/hu_stuff.o		\
		$(O)/hu_lib.o			\
		$(O)/s_sound.o		\
		$(O)/z_zone.o			\
		$(O)/info.o				\
		$(O)/sounds.o

all:	 $(O)/doom

clean:
	rm -rf $(O)

$(O)/doom:	$(OBJS) $(O)/i_main.o
	$(CC) $(CFLAGS) $(DOOM_CFLAGS) $(LDFLAGS) $(OBJS) $(O)/i_main.o \
	-o $(O)/doom $(LIBS)

$(O)/%.o:	%.c
	@mkdir -p $(O)
	$(CC) $(CFLAGS) $(DOOM_CFLAGS) -MMD -MP -c $< -o $@

# the headers each object was made from, as the compiler noted them
-include $(OBJS:.o=.d) $(O)/i_main.d

.PHONY: all clean
