#pragma once

#include <stddef.h>
#include <stdint.h>

#include <linux/netlink.h>

struct nl_sock;
struct nl_msg;
struct nl_cb;

enum nl_cb_action {
	NL_OK,
	NL_SKIP,
	NL_STOP,
};

enum nl_cb_kind {
	NL_CB_DEFAULT,
	NL_CB_VERBOSE,
	NL_CB_DEBUG,
	NL_CB_CUSTOM,
};

enum nl_cb_type {
	NL_CB_VALID,
	NL_CB_FINISH,
	NL_CB_OVERRUN,
	NL_CB_SKIPPED,
	NL_CB_ACK,
	NL_CB_MSG_IN,
	NL_CB_MSG_OUT,
	NL_CB_INVALID,
	NL_CB_SEQ_CHECK,
	NL_CB_SEND_ACK,
	NL_CB_DUMP_INTR,
};

enum {
	NLE_SUCCESS,
	NLE_FAILURE,
	NLE_INTR,
	NLE_BAD_SOCK,
	NLE_AGAIN,
	NLE_NOMEM,
	NLE_EXIST,
	NLE_INVAL,
	NLE_RANGE,
	NLE_MSGSIZE,
	NLE_OPNOTSUPP,
	NLE_AF_NOSUPPORT,
	NLE_OBJ_NOTFOUND,
};

#define NL_AUTO_PORT 0
#define NL_AUTO_SEQ 0

typedef int (*nl_recvmsg_msg_cb_t)(struct nl_msg *msg, void *arg);
typedef int (*nl_recvmsg_err_cb_t)(struct sockaddr_nl *nla, struct nlmsgerr *nlerr, void *arg);

struct nl_sock *nl_socket_alloc(void);
void nl_socket_free(struct nl_sock *sk);
int nl_socket_get_fd(const struct nl_sock *sk);
int nl_connect(struct nl_sock *sk, int protocol);
uint32_t nl_socket_get_local_port(const struct nl_sock *sk);
void nl_socket_set_peer_port(struct nl_sock *sk, uint32_t port);

struct nl_cb *nl_cb_alloc(enum nl_cb_kind kind);
void nl_cb_put(struct nl_cb *cb);
int nl_cb_set(struct nl_cb *cb, enum nl_cb_type type, enum nl_cb_kind kind,
	      nl_recvmsg_msg_cb_t func, void *arg);
int nl_cb_err(struct nl_cb *cb, enum nl_cb_kind kind, nl_recvmsg_err_cb_t func, void *arg);

int nl_send_auto(struct nl_sock *sk, struct nl_msg *msg);
int nl_recvmsgs_report(struct nl_sock *sk, struct nl_cb *cb);

struct nl_msg *nlmsg_alloc(void);
struct nl_msg *nlmsg_alloc_size(size_t max);
size_t nlmsg_get_max_size(struct nl_msg *msg);
void nlmsg_free(struct nl_msg *msg);
struct nlmsghdr *nlmsg_hdr(struct nl_msg *n);
struct nlmsghdr *nlmsg_put(struct nl_msg *n, uint32_t pid, uint32_t seq, int type, int payload,
			   int flags);
void *nlmsg_data(const struct nlmsghdr *nlh);
int nlmsg_datalen(const struct nlmsghdr *nlh);
int nlmsg_ok(const struct nlmsghdr *nlh, int remaining);
struct nlmsghdr *nlmsg_next(struct nlmsghdr *nlh, int *remaining);
struct nlattr *nlmsg_attrdata(const struct nlmsghdr *nlh, int hdrlen);
int nlmsg_attrlen(const struct nlmsghdr *nlh, int hdrlen);

int nla_ok(const struct nlattr *nla, int remaining);
struct nlattr *nla_next(const struct nlattr *nla, int *remaining);
int nla_type(const struct nlattr *nla);
int nla_len(const struct nlattr *nla);
void *nla_data(const struct nlattr *nla);
int nla_put(struct nl_msg *msg, int attrtype, int datalen, const void *data);
int nla_put_u32(struct nl_msg *msg, int attrtype, uint32_t value);
int nla_put_flag(struct nl_msg *msg, int attrtype);
int nla_put_string(struct nl_msg *msg, int attrtype, const char *str);
struct nlattr *nla_nest_start(struct nl_msg *msg, int attrtype);
int nla_nest_end(struct nl_msg *msg, struct nlattr *start);

int genl_connect(struct nl_sock *sk);
int genl_ctrl_resolve(struct nl_sock *sk, const char *name);
void *genlmsg_put(struct nl_msg *msg, uint32_t port, uint32_t seq, int family, int hdrlen,
		  int flags, uint8_t cmd, uint8_t version);
