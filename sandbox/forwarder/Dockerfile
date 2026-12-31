FROM alpine:3.20
RUN apk add --no-cache socat iproute2
COPY --chmod=755 entrypoint /usr/local/bin/
USER nobody
ENTRYPOINT ["entrypoint"]
