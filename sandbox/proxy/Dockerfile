FROM alpine:3.20
RUN apk add --no-cache squid netcat-openbsd \
 && mkdir -p /var/log/sandbox \
 && chown squid:squid /var/log/sandbox
COPY squid.conf /etc/squid/sandbox.conf
COPY --chmod=755 entrypoint refused /usr/local/bin/
USER squid
ENTRYPOINT ["entrypoint"]
