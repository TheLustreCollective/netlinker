#pragma once

#include <stddef.h>

#include <netlink/netlink.h>

void nl_socket_disable_msg_peek(struct nl_sock *sk);
void nl_socket_enable_msg_peek(struct nl_sock *sk);
int nl_socket_set_msg_buf_size(struct nl_sock *sk, size_t bufsize);
