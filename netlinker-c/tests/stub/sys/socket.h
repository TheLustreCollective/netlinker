#pragma once

typedef unsigned int socklen_t;

int setsockopt(int fd, int level, int name, const void *value, socklen_t len);
