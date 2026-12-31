// Independent Wayland client fixture. No application SDK or shell IPC.
#include <linux/input-event-codes.h>
#define _GNU_SOURCE
#include <wayland-client.h>
#include <sys/mman.h>
#include <string.h>
#include <stdio.h>
#include <unistd.h>
#include <assert.h>
#include "xdg.h"
#include "text.h"
static struct wl_compositor *com;
static struct wl_shm *shm;
static struct wl_seat *seat;
static struct xdg_wm_base *wm;
static struct zwp_text_input_manager_v3 *manager;
static struct wl_surface *win;
static struct wl_buffer *buffer;
static int finished,got,raw;
static void global(void *d,struct wl_registry *reg,uint32_t n,const char *name,uint32_t v){
#define BIND(x,t) if(!strcmp(name,#t))x=wl_registry_bind(reg,n,&t##_interface,1)
 BIND(com,wl_compositor);BIND(shm,wl_shm);BIND(seat,wl_seat);BIND(wm,xdg_wm_base);BIND(manager,zwp_text_input_manager_v3);
}
static void configure(void*d,struct xdg_surface*x,uint32_t serial){
 xdg_surface_ack_configure(x,serial);
 wl_surface_attach(win,buffer,0,0);wl_surface_damage(win,0,0,128,128);wl_surface_commit(win);
}
static void enter(void*d,struct zwp_text_input_v3*i,struct wl_surface*w){
 zwp_text_input_v3_enable(i);
 zwp_text_input_v3_set_content_type(i,0,ZWP_TEXT_INPUT_V3_CONTENT_PURPOSE_PASSWORD);
 zwp_text_input_v3_commit(i);
}
static void receive(void*d,struct zwp_text_input_v3*i,const char*value){assert(!strcmp(value,"中文🎬"));got=1;}
static void done(void*d,struct zwp_text_input_v3*i,uint32_t n){
 assert(got && n==1);
 zwp_text_input_v3_disable(i);zwp_text_input_v3_commit(i);finished=1;
}
static void map(void*d,struct wl_keyboard*k,uint32_t fmt,int fd,uint32_t size){close(fd);}
static void key(void*d,struct wl_keyboard*k,uint32_t serial,uint32_t time,uint32_t code,uint32_t state){
 if(raw && state){assert(code==KEY_A);finished=1;}
}
static void noop(){}
int main(int argc,char **argv){
 raw=argc>1;alarm(15);
 struct wl_display *display=wl_display_connect(NULL);assert(display);
 struct wl_registry *reg=wl_display_get_registry(display);
 const struct wl_registry_listener rl={global,noop};
 wl_registry_add_listener(reg,&rl,NULL);wl_display_roundtrip(display);
 assert(com && seat && shm && wm && manager);
 struct wl_keyboard *keyboard=wl_seat_get_keyboard(seat);
 const struct wl_keyboard_listener kl={map,noop,noop,key,noop};
 wl_keyboard_add_listener(keyboard,&kl,NULL);
 const struct zwp_text_input_v3_listener il={enter,noop,noop,receive,noop,done};
 if(!raw)zwp_text_input_v3_add_listener(zwp_text_input_manager_v3_get_text_input(manager,seat),&il,NULL);
 int fd=memfd_create("wayland-test",0);assert(fd>=0 && !ftruncate(fd,65536));
 struct wl_shm_pool *pool=wl_shm_create_pool(shm,fd,65536);
 buffer=wl_shm_pool_create_buffer(pool,0,128,128,512,WL_SHM_FORMAT_XRGB8888);
 close(fd);
 win=wl_compositor_create_surface(com);
 struct xdg_surface *x=xdg_wm_base_get_xdg_surface(wm,win);
 const struct xdg_surface_listener xl={configure};
 xdg_surface_add_listener(x,&xl,NULL);
 struct xdg_toplevel *top=xdg_surface_get_toplevel(x);
 const struct xdg_toplevel_listener tl={noop,noop};
 xdg_toplevel_add_listener(top,&tl,NULL);
 wl_surface_commit(win);
 while(!finished)assert(wl_display_dispatch(display)>=0);
 wl_display_roundtrip(display);usleep(250000);
 wl_display_disconnect(display);
 puts(raw?"seat key OK":"v3 commit_string + done OK");
}
